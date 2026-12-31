# Farming and renewable resources

![Back after exploration: a ripe field, the new oak and three cows](return.png)

## Your first harvest

On the Surface, cut ferns for seeds. Craft a wooden hoe with **C** and two
wood. Aim with the arrows and tap **Space** to till clear grass or dirt.
Select seeds and press **R** to plant. Walk freely over the rows. **R** picks
a ripe crop; press again with planting stock selected to replant. **X** on
empty soil restores the original ground. Growing plants resist ordinary
swings, walking, building and removal. Creeper blasts can clear them.

| Plant | Starter | Dry / irrigated, game seconds | Harvest | Food |
| --- | --- | ---: | --- | --- |
| Wheat | Fern seeds | 150 / 75 | 2 wheat + 2 seeds | Oven: 3 wheat → bread, 55 |
| Carrot | 2 seeds + flower | 120 / 60 | 3 carrots | 10 each |
| Potato | 3 seeds | 180 / 90 | 2 potatoes | 5 raw, 32 baked |
| Tomato | 2 seeds + apple | 135 / 67.5 | 4 tomatoes | 10 each |

Craft vegetable starters by hand. Each vegetable is also its own planting
stock. **Space** eats it. Keep one back. A dry wheat cycle costs 22.5 hunger
at rest, before work; two plots feed a small camp and leave grain for stock.
The starter test gathers two trees, two rocks and two ferns with the default
bag and makes a hoe, bench, oven and first loaf. Both plots are replanted,
with two seeds and one wheat left. Cooking also uses the existing oven for
beef and pork. One fish makes one 38-food meal.

Water within three tiles of a plot's center, including across chunk seams,
provides continuous irrigation. Wood and iron hoes last 18 and 72 uses and
cost 6 and 3 stamina respectively. Make a can at a bench and tap **Space**
facing a dry plot for 90 seconds of moisture. A full can waters 12 plots;
face water and press **Space** to refill. Rain wets the whole Surface and
leaves a 45-second tail. Crops keep growing at night and through drought.

Craft a composter at a bench, place it and use **R** like other stations.
Four seeds yield one fertilizer; two flowers and one wheat yield two; one
of each vegetable yields three. **R** applies one dose per growing plant
for 45 percentage points of progress. Station recipes use the existing
batch and post-consumption capacity checks in `resources/recipes.ron`.

An axe harvest now includes an acorn with tree loot. **R** plants an oak
on open grass (300 seconds dry) or a cactus on sand (240). Both reserve
their solid cell immediately. Clear the four adjacent cells of obstacles;
avoid standing on the planting spot or planting under animals. Maturation
returns control to normal vegetation, axe drops, wind, collision, shadows
and particles. Flowers can be moved and replanted as daisies. No automatic
spread, ore replenishment or underground farming.

## Livestock and fishing

Hold wheat for sheep and cattle or carrots/potatoes for pigs. Walk slowly,
open the door with **R** and lead them through. Switch away from food to
stop attracting them. Fleeing and swimming take priority over following.
Fence a few open tiles and keep the door closed once the herd is inside.
Face each calm, dry adult and press **R**. Within 60 seconds, two of the same
species less than 56 pixels apart with a clear path can have one offspring.
Leave a free cardinal neighbor beside the second parent. If there is no
room, keep the food and try again. Parents rest for 180 seconds; young
take 240 seconds to mature. No maintenance feeding or autonomous breeding.
Shears yield two cloth every 180 seconds from an adult sheep. Use **Space**
to shear. Normal animal damage, meat and hide drops still apply.

Use a bench for a wooden rod or an anvil for iron. Face water and tap
**Space**. Wait for the bite prompt (5 or 3 seconds) and tap **Space** again
within six seconds. The rods last 16 or 48 catches. Turning away cancels
the cast. Ripples reuse the swimming wake buffer.

## Session architecture

- `Game::farm` owns a monotonic game-time counter, cumulative rain exposure
  and sparse Surface plot maps indexed by signed chunk and global cell.
  `Plot` records a crop definition, time and moisture baselines, can exposure,
  irrigation and fertilizer. Six definitions in `gameplay/farming.rs` tie
  planting items to durations, visual stages and yields. No shared RNG.
- Progress is `(age + wet exposure) / duration + fertilizer`, capped at
  maturity. Permanent irrigation credits the full age. Else use the larger
  of accumulated rain and can exposure. This avoids double credit during
  overlap and can undercount separate wet periods. Rain intensity ≥0.15
  counts. Sleeping advances timers and existing moisture to dawn without
  inventing new rain. Pausing stops elapsed growth; forward clock speed
  scales it. Seeking a sky preview does not age a farm.
- Only resident chunks are checked, once per game second and when chunks
  arrive. Time outside the resident square or on another layer costs one
  shared clock update. A return can jump directly to the appropriate stage;
  elapsed time never creates items. Harvest stages the bag and remaining
  drops, checks the 128-drop limit, then commits and resets that plot. If
  capacity fails, everything stays put. Destruction deletes the timer.
- `Stream::cultivated` holds the last visible features, separate from natural
  clearings and construction. A signed edit updates its owner, overlapping
  one-cell margins and pending snapshots. Regeneration replays clearings
  before cultivated features, so felling a planted oak does not bring back
  the original tree. A dirty chunk rebuilds once per frame, even when every
  plant ripens together. No per-plant Bevy entities or textures.
- First feeding, birth or shearing assigns a stable nonzero session ID.
  Each managed `Mob` lives in exactly one of the active list or the separate
  `(layer, Mob)` herd. Moves transfer ownership; current coordinates determine
  residency independently of the original recruitment site. Dormancy freezes
  movement and preserves health, position, identity and absolute deadlines.
  Return checks collision and restores livestock ahead of wildlife, making
  room by sleeping distant wildlife when necessary. Building also checks
  sleeping livestock. At most 24 managed animals share the existing 48 active
  slots. The ordinary 96-entry wildlife cache cannot evict them. Deliberate
  kills and explosions still matter.
- All state lasts for the session, including respawn. Replacing generation
  settings starts a fresh world. For future saves, store crop seed IDs and
  elapsed counters, signed journals, the next animal ID, layer and one record
  per managed animal. Resolve crop definitions on load. Rebuild derived
  render state rather than serializing Bevy entities.

## Captures

| Planting and watering | Rain |
| --- | --- |
| ![First column watered; oak sapling below the field](planting.png) | ![Wet rows at different stages](rain.png) |
| **Feeding and birth** | **Ten chunks away** |
| ![Two parents and a smaller calf](birth.png) | ![Home evicted during exploration](away.png) |
| **Night after returning** | **Harvest** |
| ![Lanterns and tree shadow](night.png) | ![Harvest particles and seed gain](harvest.png) |
| **Replant** | |
| ![New wheat in the harvested cell](replant.png) | |

`MINICRAFT_PLAY=farm` uses a generated meadow, a prepared pen and tools,
two positioned cows, scripted player positions and keyboard actions. It
accelerates time, overrides weather and asserts wet/dry ground, birth,
eviction, all three animals returning, mature wheat and oak, harvest and
replant. The first stress replay ran out of stamina trying to water half
the field immediately after tilling it. Watering one column now leaves
an adjacent dry comparison. A stale first frame on return led to checking
new arrivals immediately. The starter test uses normal 60 Hz vitals and
growth but positions the player and invokes recipes directly. Neither is
a human playtest. **F9 → Farm** shows the facing Surface cell, stage,
progress, moisture and herd counts; it can advance farm timers by a minute.
Inspect individual animals for ID and remaining cooldowns.

## Design and tradeoffs

The local Minicraft+ farm, crop, sapling, composter, sheep, can, rod and
recipe classes informed the choice of actions. The Rust game uses explicit
player actions and elapsed time in place of stochastic tile ticks. This
keeps returns predictable and makes sleep cheap. A deadline heap would
need cancellation and rescheduling for moisture, destruction and replanting;
a bounded resident scan was sufficient in the measurements below.

Feeding or shearing gives a clear signal of player investment. Inferring
ownership from enclosure geometry would require flood fills around open
doors and unloaded borders. A managed animal wanders around the latest
care location; it keeps its original natural recruitment site. The cap
allows a simple separate dormant vector. Active AI and draw pools keep
their existing bounds.

The crop stages and both soil textures come from the project's remastered
art. They are composited once in the packed terrain atlas with muted
furrows, a one-pixel contact shadow and a raised leaf mask. The cactus bud
uses a nearest-neighbor reduction. Fields use the existing sun, moon, cloud,
wetness and local light path; mature trees resume projected shadows.
Fences and furniture still overlay their underlying surfaces: rebasing
the seven overlay bits makes room for the composter. It shares the chest
shadow proxy. The two packed 256-layer banks still fit both color and
relief. The additional 16 inventory icons are shared assets.

## Verification and reproduction

Linux, Ryzen 7 5700X, NVIDIA GeForce RTX 5060, Vulkan 620.85.02. Seed 42,
Cargo release, locked dependencies, default generation unless stated.
Run in separate empty capture directories. The timing tests are opt-in.

```sh
cargo test --locked --release -- --ignored --nocapture --test-threads=1 \
  farm_cpu pasture_cpu creature_cpu obstacle_cpu rendering_cpu_baseline \
  construction_cpu streaming_crossings
cargo build --locked --release --features debug-tools
MINICRAFT_PLAY=farm MINICRAFT_CAPTURE=target/farm-run target/release/minicraft-rust-edition
```

`cargo fmt --check`, Clippy with `--locked --all-targets -- -D warnings`
and `cargo test --locked` passed: 16 tests with `--no-default-features`,
158 default, 165 with `--features debug-tools`. Each game suite also has
20 ignored checks including benchmarks and an optional GPU integration
test. Native release checks: default window launch and timed smoke, debug
farm, build, gathering, combat and six full stair routes. The first layer
run hit a 100-second harness timeout during lap two; the extended run
finished all six. The default smoke was stopped on a timer. X11 reported
an Xft settings reload warning.

The tests exercise negative coordinates, margins, journal reconstruction,
light blockers, full bag and drop capacity, replanting, fertilizer, weather,
sleep, pause, respawn, a blast, fishing, species preferences, fence and
door interaction, shearing and breeding. A managed trio survives an Iron
visit, 256 sleeping wildlife insertions and a full 48-mob return with
unique IDs, including a parent that crossed zero while injured.

### Native timings

The original checkout was `b584711`. First measurements used inconsistent
presentation pacing. To compare like for like, rebuilt that same revision
and repeated the 1280×720 `build` replay on X11 in baseline / revised /
revised / baseline order. Each run includes 120 diagnostic samples in the
existing capture windows. Values are median / p95 milliseconds, rounded;
camera diagnostics are a subset of frame work.

| Run | Frame interval | Camera CPU | Camera GPU | Shadow GPU |
| --- | ---: | ---: | ---: | ---: |
| Baseline 1 | 16.667 / 16.775 | .248 / .315 | .351 / .826 | .019 / .036 |
| Revised 1 | 16.670 / 16.778 | .233 / .291 | .360 / .652 | .022 / .027 |
| Revised 2 | 16.662 / 16.797 | .234 / .283 | .355 / .442 | .019 / .024 |
| Baseline 2 | 16.666 / 16.838 | .254 / .303 | .350 / .414 | .019 / .024 |
| Farm replay | 16.661 / 18.257 | .226 / .287 | .288 / .434 | .011 / .017 |
| Final farm replay | 16.610 / 19.339 | .303 / 1.371 | .260 / .329 | .011 / .015 |

The farm rows cover the whole scenario including readbacks, rain, travel
and a different camera zoom. Each run populates 24 plots via live controls.
Only the last row includes the final livestock wandering anchor change.
Frame intervals include presentation throttling. The sample count and
variable GPU tail do not support a claim of a speedup.

Six repeated layer routes with no staged farm ended each lap on 139 image
assets. Process RSS at the Surface night checkpoints went from 760,708 to
808,288 KiB. This includes the driver, capture and caches; stable asset
counts alone cannot establish a memory plateau. Farm storage scales with
deliberate world changes. Empty restored plots release their records.

### CPU measurements

Microseconds, optimized builds. The original and revised runs used the
same benchmark fixtures. Creature measurements are per tick, medians of
seven batches with observed ranges; the other rows give median / p95.
Rendering uses 60 samples after ten warmups. Crossings time 40 moves,
including the wait for five chunks each. These are individual local runs;
background jobs and desktop load were uncontrolled.

| Work | Baseline | Revised |
| --- | ---: | ---: |
| 24 mixed creatures | 4.427 [4.384–4.447] | 4.433 [4.417–4.451] |
| 48 mixed creatures | 10.224 [10.119–10.461] | 10.264 [10.251–10.271] |
| 48 enemies with obstacles | 23.524 [23.470–24.082] | 23.347 [23.336–23.526] |
| 64×64 tile image | 599.70 / 666.76 | 590.03 / 731.71 |
| Edited tiles, shore and particle sites | 699.02 / 777.21 | 658.80 / 801.27 |
| Dense construction, same work | 685.04 / 804.12 | 683.35 / 824.21 |
| Stream crossing | 4582 / 4696 | 4553 / 4599 |

New workload: flat seed-42 field, frequency and vegetation zero, 51 batches,
one cell map per owner. Each batch writes the wheat plots, jumps a day,
applies simultaneous maturity and builds one image, shore and particle
site set. Timings exclude player input, inventory and GPU upload.

| Plots | Plant writes, µs | Maturity, µs | Owner rebuild, µs |
| ---: | ---: | ---: | ---: |
| 16 | 2.18 / 2.36 | 1.43 / 1.62 | 620 / 763 |
| 512 | 60.10 / 63.49 | 36.20 / 39.28 | 614 / 756 |
| 2,048 | 264.73 / 339.96 | 153.59 / 293.42 | 592 / 760 |

With 64,000 distant timer records across 1,000 absent chunks and two
unrelated resident chunks, 10,000 rainy 100-second advances and refreshes
averaged 0.028 µs each. This synthetic check omits the distant visual
journal. A `Plot` occupies 48 bytes (2.93 MiB for those timer values);
`Mob` occupies 144 bytes, or 3,456 bytes for 24 values, before keys,
layer tags, journal copies, alignment and collection capacity. These are
type sizes, not measured allocations. Two fenced pens with 12 cows each
cost 0.635 / 1.291 µs per tick holding an axe and 2.629 / 2.667 holding
wheat across 31 batches of 180 steps. The test checks enclosure bounds.

### Remaining work

Human playtesting is still needed for progression, animal targeting in a
crowded pen and legibility of early shoots. The native replay stages the
pair and checks an ordinary birth; it does not measure time to find and
lead a naturally spawned pair. The large field is a CPU fixture, with no
large-field GPU or mass-harvest timing. The F9 controls were compiled and
covered by the debug build, without manual pointer testing. Future polish:
measure worst-case simultaneous rebuilds across many chunks, longer RSS
soaks, a distinct shorn coat, more fishing feedback and a way to release
managed animals at the cap. Bone meal, milk, crop wind animation, wild
regrowth, alternate-layer crops and disk saves are outside this implementation.
