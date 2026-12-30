# Crafting & Building

This experiment connects the [gathering trip](../gameplay/README.md) and
[six layers](../layers/README.md) to a campsite you can return to. A single
tree supplies enough wood to make a workbench. An iron pick opens a route to
gems, and a trip to the Sky makes a brighter lamp possible. The campsite
below spans two chunks, with an outdoor workshop across x = 0.

| Day | Midnight |
| --- | --- |
| ![Wooden room, stone wall and fenced yard beside water](day.png) | ![Lantern on a wood floor and torch in the yard](night.png) |

## First session

Run `cargo run --release --locked`. Start on the Surface with an axe, pick
and two apples. **Session only:** closing the game or applying different
generator settings discards the world edits, chest contents and character
progress. Travel, streaming and rebuilding the same world preserve them.

1. Equip the axe (**1**), face a tree and hold **Space**. Walk over the
   drops. Open **C**, press **Enter** once for four planks, then **Down**
   and **Enter** for a workbench. Keep one wood for that second recipe.
2. Close with **Esc**. Select the bench with **1–6** or **E**, arrows,
   **Enter**. Aim at an adjacent clear tile with the arrows. Press **Space**
   on a green outline. Face the bench and press **R**. It cuts six planks
   per wood; splitting by hand gives four.
3. Place planks directly as flooring. Make walls, a door and a chest at
   the bench. Leave the door accessible from outside. **R** toggles it,
   and **X** returns a placed item to the pack. Lift furniture first,
   then lift the floor underneath if needed.
4. Mine two rocks with **2** for six stone, make a furnace and bring wood
   along to the Iron Caves. The pack shows stair bearings. Stand on a stair
   and press **F**. Three iron ore and three wood yield six bars: enough for
   an anvil and iron pick if you also have two stone and one more wood.

| Context | Controls |
| --- | --- |
| World | **WASD** walk, **Left Shift** sprint, arrows face without walking, **Space** use/place, **R** interact, **X** recover, **Q** drop one. |
| Pack | **E** or **Tab** toggle, **WASD** or arrows select, **M** move/swap, **Enter** finish a move or equip, **Esc** cancel/close. |
| Recipes | **C** hand craft or **R** at a station. **W/S** or **↑/↓** choose, **Tab** cycle nonempty categories, **A/D** or **←/→** change quantity, **M** maximum, **Enter** craft, **Esc** close. |
| Chest | **R** open, **Tab** change source, **WASD** or arrows select, **Enter** transfer as much of the stack as fits, **Space** transfer one, **Esc** close. |

The menus use the game's Bevy UI and bundled pixel font. The selector
scrolls through seven visible recipes. `+` means an affordable batch exists,
`-` means unavailable and `?` identifies a discovery requirement. The detail
pane shows the output, use, available/required amounts, maximum batch and
reason an action failed. A successful craft resets quantity to one.
The menu takes keyboard focus and suspends movement, gathering and vital
drain. The environment continues to run. Developer controls stay behind
`debug-tools`; the game checks the input block before processing actions.

| By hand | At the bench |
| --- | --- |
| ![Four planks for one wood, with controls](hand.png) | ![Workbench recipe list, six planks per wood](bench.png) |
| ![Chest recipe with zero of four planks](missing.png) | ![Anvil requires discovering an iron bar](locked.png) |

## Materials, tools and stations

The [recipe file](../../../resources/recipes.ron) has 28 definitions:
five by hand, twelve at the bench, two at the furnace, five at the anvil,
two at the loom and one each at the oven and dye vat. The
[item table](../../../src/player/gameplay/items.rs) has 37 entries and
supplies names, icons, structure mappings and tool properties. The pack
and each chest hold twelve slots. Tools are individual items, chests and
stations stack to three, and other items stack to nine.

| Where to go | What to do with the haul |
| --- | --- |
| Surface | Wood and stone give tools, the bench, walls and stations. Fern seeds plus wood make torches. Bake two seeds into two loaves at an oven. Bread restores 55 hunger; apples restore 28. |
| Surface workshop | Weave two flowers into one cloth or one cactus into two at a loom. Two cloth and three planks make a bed at the bench. |
| Iron Caves | Smelt ore with wood. Holding a bar reveals the anvil recipe. Forge an iron axe or pick with two bars and one wood. |
| Gold Grotto | Smelt gold the same way. Use lapis and a bed in the dye vat for a blue bed. Both beds work alike. |
| Sky | Combine sky ore, a gold bar and a torch at the anvil for a lantern. |
| Lava Depths | Mine gems with an iron or gem pick. Forge a gem pick with two gems and one bar of each metal. |
| Obsidian Dungeon | Mine obsidian with the gem pick. Obsidian and wood provide a second route to making another gem pick at the anvil. |

Stone, iron and gem tools have 24, 56 and 96 uses and deliver one, two
and three points of work per strike. Higher power saves time, stamina and
wear; the resource yield stays fixed. A deliberate **Space** press on a
spent tool repairs it for 30 stamina. The player can revisit earlier layers
with better tools. Stairs remain usable independently of equipment.

| Storage | Smelting |
| --- | --- |
| ![One wood stored, chest selected as the source](chest.png) | ![Furnace with materials for two batches](furnace.png) |

### Rules and failure cases

- [Recipes](../../../src/player/gameplay/crafting.rs) use typed item IDs
  and embedded RON, parsed once at startup. Unknown fields/IDs, duplicate
  IDs or equivalent definitions, invalid stations, empty station lists,
  repeated or zero ingredients, self-inputs and invalid output sizes fail
  early. The one-to-three ingredient limit matches the panel. Editing the
  catalog requires a rebuild. Serde and RON are optional game dependencies;
  the generator stays independent of Bevy and assets.
- The discovery mask records items held during the session, including craft
  results. Spending the last bar does not relock the anvil. A station's book
  filters by station and category. The menu and transaction use the same
  inventory simulation.
- A craft works on a copy of the pack. Consume the smallest matching stacks
  first, then merge and insert every output. Commit the copy only if the
  whole batch fits. In a full pack with two wood in one slot and no planks,
  making four planks fails, but making eight works: it uses the last wood
  and frees that slot. `max` searches downward from the ingredient bound
  because binary search would miss such cases.
- Chest transfers deduct exactly the accepted count and preserve tool wear.
  Chests start empty, including fixed chests in village ruins. Player-built
  chests must be emptied before recovery. If the pack cannot hold the
  recovered item, it stays in the world. Generated landmarks cannot be lifted.
- Beds work from 18:00 until 06:00 with at least 15 hunger. Rest costs ten
  hunger, restores all stamina and up to three health, and sets the clock
  to 06:00. Natural weather advances across any intervening fronts. Wind,
  wetness and rain ease toward the new target. Paused weather stays paused.

## Placement, persistence and presentation

| Valid target | Occupied target |
| --- | --- |
| ![Green preview over a player-built floor](aim.png) | ![Red fence preview over the workbench; all three fences remain](blocked.png) |

The [placement check](../../../src/player/gameplay/building.rs) is shared by
the preview and the action. The adjacent cell must be loaded and clear of
the player footprint, dropped items, plants, resources, stairs, ruins and
other structures. It rejects swimming, both water depths, rock, lava and
void. A player-built floor can support one object. Floors and open doors
are walkable; all other built objects occupy a full cell. A door cannot
toggle through the player. Occupied or invalid targets consume nothing.

**Storage model.** `Feature::Built` and `Feature::OnFloor` preserve the
original terrain and elevation. A single placement holds the current
structure, including door state, and whether a paid floor lies under it.
Removing the top object reveals that floor. Removing the last object
deletes its journal entry. The chest inventory lives separately in `Game`,
keyed by layer and signed global cell. Opening a chest allocates its
inventory on demand. Recovering it removes that inventory.

**Streaming.** [Stream](../../../src/streaming.rs) records each edit for
the owning chunk and any one-cell margins that include it. Signed Euclidean
division keeps the two sides of zero consistent. One placement affects one
chunk in the interior, two on a seam or four at a corner. The stream drops
pre-edit pending tasks for those keys and updates resident data immediately.
A worker regenerates the base from immutable settings, applies harvested
cells, then places the current structures from its per-chunk snapshot.
This preserves a structure on a cleared rock and leaves the cleared ground
when it is removed. The existing limits remain four pending tasks and 25
resident chunks. Journal and chest memory grows with the session's edits.

**Drawing.** The edit path coalesces dirty chunk keys. It rebuilds the
affected tile image, `Shore` and particle `Sites` on the frame thread,
retaining the image handle, meshes, material bindings and water depth.
Generation and initial image construction use Bevy's async compute pool.
There is no per-building entity or extra render pass. The ghost, chips on
placement/recovery and sparks from the furnace, oven or anvil reuse the
sprite pool. Bursts share the existing 64-chip budget.

- [Connections](../../../src/rendering/transitions.rs) use two cardinal
  neighbors and the diagonal for each quadrant. Walls join their own
  material and doors. Floors continue under furniture. Fences use posts
  and directional rails; only the other three families need inner corners.
  The same neighbor queries work across margins. Tests enumerate all 256
  masks per family and check mixed materials and doors.
- [Color and relief](../../../src/rendering/atlas.rs) now have 384 logical
  8×8 quadrants each. Packing two banks vertically into 256 physical 8×16
  array slices keeps the existing device limit. The low byte selects a
  slice, the high bit selects its half. Terrain and particle occlusion
  address both banks. Water retains 8×8 sampling. Transparent pixels on
  construction sample the underlying terrain or paid floor via the
  otherwise unused animation byte.
- A chunk records lamp offsets in `Shore`. The local-light selector ranks
  torches (68 px radius) and lanterns (108 px) with other available lights.
  It retains at most eight lights with eight local blockers each. Torch
  flame pixels pulse independently of the lighting field. Solid walls,
  closed doors, furnaces and ovens use the rock proxy; lower furnishings
  and fences use a fern proxy and do not block short local-light rays.
  Opening a door removes its blocker. These are approximate shadow and
  reflection silhouettes. Particle occlusion samples sprite relief,
  including transparent cutouts. No roof is inferred: rain can reach the
  room and sleeping does not confer a weather shield.

| Making iron bars | Rain after opening the door |
| --- | --- |
| ![Brief furnace sparks after closing its menu](sparks.png) | ![Open doorway in the rain and a lit yard](rain.png) |

## Reference and visual checks

The local Minicraft+ checkout was at
[`65420db`](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671/src/client/java/minicraft).
The reference points were `item/{Inventory,Recipe,Recipes,FurnitureItem}`,
`screen/{CraftingDisplay,RecipeMenu}`, the crafter, chest, bed and lantern
under `entity/furniture`, and the floor, wall, door, fence and torch tiles.
Those supplied interaction ideas: station-specific choices, material counts,
recoverable furniture, connected pieces and utility objects. This experiment
uses its own costs, discovery rules, inventory transactions and signed chunk
storage. The build and runtime use only files in this project. The existing
item, tile, entity, HUD and font sheets come from `resources/assets/textures/`;
see [asset credits and license](../../../README.md#run).

The [construction replay](../../../src/debug/capture/build.rs) uses the
actual renderer and injects keys after Bevy input. It finds a waterside
plot centered at `(-4, 3)` on seed 42, clears vegetation and supplies wood
and stone. It crafts planks and a bench, places the bench on a prepared
floor, attempts a blocked fence placement and browses the bench. The
remaining cottage, yard, supplies and camera positions are scripted
fixtures. The replay then deposits one wood, smelts iron, opens the door,
forces eviction, revisits the site, descends to Iron and returns. It
checks the open door, retrieves the wood, recovers the chest and checks
the final inventory. This exercises the game controls without requiring
a full resource-gathering playthrough for every capture.

![After eviction and a round trip underground: the chest is gone and the floor remains](return.png)

The first captures exposed terrain detail behind text, wood showing
through the lawn around fence rails and lights, and a missing invalid
placement example. The revised panel has a nearly opaque backing. Outdoor
sprites now show the ground through their gaps. Preview positions use the
same origin shift as the other effects. The gallery uses unscaled crops
from 1280×720 captures. Open the complete storage frames to inspect the
integer UI scale at [640×360](small.png) and [1920×1080](large.png).

| Wet shoreline on `5188bb1` | Same replay after the change |
| --- | --- |
| ![Player stepping on wet sand before crafting](before.png) | ![Player stepping on wet sand with the expanded atlas](after.png) |

These are visual comparisons. Streaming completion can shift the phase
of rain and animation. The cloud inside-corner and cross-chunk underside
tests still run, as does the explicit draw-order regression for steps and
splashes below the player and pickups above. The native occlusion test
also reads a second-bank quadrant at and below its relief height.

![Sky replay showing the cloud corners and exposed undersides after repacking](sky.png)

## Measurement protocol

Baseline: `5188bb1` (walk particles and Sky tiling). Comparison: the
working tree with crafting enabled. Both used Rust 1.100.1, Bevy 0.20.1,
Cargo's optimized `release` profile with `debug-tools`, Linux 7.3.10,
Ryzen 7 5700X (8 cores), 15.5 GiB RAM and an RTX 5060, Vulkan driver
620.85.02. The replay used seed 42, default terrain settings, a fixed
16,666,667 ns simulation step, scripted weather and particle seed 42.
The renderer reported environment reflections and compute particles with
65,536 slots and compacted indirect drawing. Stay on the same renderer
and device when comparing timings.

The [normal replay](../../../src/debug/capture/play.rs) visits the same
shore, tree, rock, cactus and pack states on both builds. It pauses virtual
time at frame 2016, clears effects at 2140, hides gameplay at 2260 and
opens the pack at 2380. Each window below has 100 observations at
1280×720. The construction route has four 30-frame windows on the new
build only. Each entry is the **median / nearest-rank p95**.

`sample` records the real interval between `Last` system calls followed by
the latest Bevy render diagnostics for camera CPU, camera GPU and object
shadow GPU time. The interval includes scheduling and any readback stalls.
The camera spans exclude gameplay and parts of the frame. The GPU values
can lag the corresponding CPU frame. These clocks overlap; do not sum
them or interpret the interval as a monitor refresh rate. The furnace
window includes a screenshot request at frame 330.

### Matched gameplay, milliseconds

| Frames and state | Interval before → after | Camera CPU before → after | Camera GPU before → after |
| --- | --- | --- | --- |
| 2040–2139, swimming with wake | 1.1796 / 1.3592 → 1.1961 / 1.3872 | 0.2267 / 0.2548 → 0.2299 / 0.2614 | 0.3090 / 0.3105 → 0.3123 / 0.3156 |
| 2160–2259, effects cleared | 1.1888 / 1.3897 → 1.2102 / 1.4170 | 0.2283 / 0.2579 → 0.2310 / 0.2642 | 0.3116 / 0.3141 → 0.3146 / 0.3190 |
| 2280–2379, gameplay off | 1.1447 / 1.2704 → 1.1465 / 1.3264 | 0.2170 / 0.2406 → 0.2194 / 0.2560 | 0.2911 / 0.2939 → 0.2906 / 0.2939 |
| 2400–2499, pack open | 1.1692 / 1.3717 → 1.1825 / 1.4458 | 0.2286 / 0.2487 → 0.2243 / 0.2636 | 0.3095 / 0.3116 → 0.3126 / 0.3151 |

Both runs reached frame 2500 at `(8, -37)` with 25 resident chunks,
105 generated, one drop and eight health. Object shadows measured
0.0090 / 0.0092 ms throughout these windows. With the wake visible,
camera GPU rose 0.0033 ms (1.1%) and interval p95 rose 0.0280 ms.
The pack window had the largest interval p95 increase, 0.0741 ms.
Worker generation, including replaying edits and excluding image building,
measured 831 / 976 → 820 / 1,061 µs across the 105 chunks. Its tail rose
despite a lower median.

### Construction replay, milliseconds

| Frames at 1280×720 | Interval | Camera CPU | Camera GPU | Object shadows GPU |
| --- | ---: | ---: | ---: | ---: |
| 203–232, day | 1.0722 / 1.9298 | 0.2266 / 0.2451 | 0.3014 / 0.3110 | 0.0192 / 0.0220 |
| 255–284, night | 1.1367 / 1.4371 | 0.2254 / 0.2552 | 0.3080 / 0.3169 | 0.0189 / 0.0218 |
| 319–348, furnace menu | 1.1010 / 1.5658 | 0.2206 / 0.2663 | 0.3249 / 0.3425 | 0.0125 / 0.0154 |
| 443–472, rain | 1.0392 / 1.3835 | 0.2195 / 0.2724 | 0.3521 / 0.3622 | 0.0123 / 0.0159 |

| Output size | Day camera GPU | Night camera GPU | Furnace camera GPU | Rain camera GPU |
| --- | ---: | ---: | ---: | ---: |
| 640×360 | 0.2796 / 0.2888 | 0.2835 / 0.2880 | 0.2993 / 0.3054 | 0.3260 / 0.3325 |
| 1920×1080 | 0.2959 / 0.3090 | 0.2967 / 0.3438 | 0.3180 / 0.3287 | 0.3256 / 0.3310 |

All three runs reached frame 540 and produced 13 captures each. Integer
presentation scaling changes the visible area. Camera position, clock
and weather also vary between scenes, so these rows cannot isolate
menu overhead or the price of a single light. These short windows exclude
the actual placement and eviction frames.

### CPU work, uploads and streaming

The [rendering benchmarks](../../../src/rendering_benchmarks.rs) use ten
warmups and 60 timed samples per operation, on chunk `(0, 0)` with 64×64
interior cells and a one-cell margin. Values below are **µs**.

| Operation | Before | After |
| --- | ---: | ---: |
| Build 131,072-byte tile image | 595.11 / 736.38 | 606.43 / 608.61 |
| Water image and shore, 17,424-byte image | 94.96 / 98.11 | 92.90 / 95.76 |
| Clear `(2, 1)`, then time tiles + shore + particle sites/occluders | 703.17 / 845.47 | 678.50 / 680.87 |
| Dense tiles + shore + particle sites/occluders | — | 645.80 / 649.03 |
| Place and remove one fence, journal and live cell only | — | 0.23 / 0.25 |
| All twelve bench recipes, maximum batch per recipe | — | 0.300 / 0.329 |

The dense case fills 2,801 eligible grass and sand cells with a repeated
mix of floors, walls, chests and lanterns. It measures CPU reconstruction
only. It does not time drawing that many casters or ranking their lights.
The journal pair uses interior cell `(1, 1)` and excludes validation,
effects, image reconstruction and upload. The [recipe timing](../../../src/player/gameplay/tests.rs)
uses 101 samples of 1,000 sweeps with the starter pack plus nine wood
and seven stone, reporting time per sweep. It excludes HUD drawing.

On this device, creating and uploading a tile texture with a synchronous
wait took 44.90 / 46.50 µs; even an empty submit and wait took
23.80 / 24.58 µs. Normal rendering queues work asynchronously. The
opt-in [streaming test](../../../src/streaming/tests.rs) took 4.505 /
4.542 ms for one crossing with five replacements, across 40 crossings.
The main cost of a construction edit is still refreshing complete dirty
chunks. Four corners meeting at a single edit can require four such
refreshes on the same frame. This experiment did not measure a worst-case
corner frame or change the task pool.

### Memory and return trips

The [layer replay](../../../src/debug/capture/layers.rs) follows Surface →
Sky → Surface → Iron → Gold → Lava → Dungeon and takes the same stairs back
through Lava, Gold and Iron to the Surface. The visual run completed six
laps (60 transitions, 132 day/night checkpoints). The separate soak makes
50 laps, **500 transitions**, without building or taking screenshots.

| Soak measurement | Before | After |
| --- | ---: | ---: |
| Landing tile available, median / p95 | 3.993 / 5.651 ms | 4.042 / 5.141 ms |
| All 25 chunks resident, median / p95 | 19.330 / 22.879 ms | 18.979 / 22.348 ms |
| Entities / images on each return | 377 / 82 | 378 / 106 |
| Terrain / water / floor materials on each return | 25 / 25 / 25 | 25 / 25 / 25 |
| Pending tasks on each return | 0 | 0 |
| Linux `VmRSS`, lap 1 → 10 → 50, KiB | 526,952 → 617,568 → 631,436 | 526,712 → 621,656 → 631,728 |
| wgpu allocated bytes at lap 50 | 51,552,672 | 52,189,552 |
| wgpu reserved bytes at lap 50 | 268,435,456 | 268,435,456 |

`VmRSS` is process resident memory, including allocator retention. It
continued to rise on both runs. The device report covers wgpu's allocator
and excludes other GPU users and driver costs. Stable entity and image
counts show that the route reuses resources; they cannot rule out leaks.
The construction replay separately checked a populated chunk through
eviction and travel. Its 378 entities at hand crafting grew to 388 as
effect sprites were pooled, then stayed at 388 through the return. Image
count remained 106. Normal gameplay peaked at 30 effect sprites and two
drops in both builds.

Fixed costs can also be calculated from the layouts:

- The richer feature field changes the stored payload from ten to eleven
  bytes per cell. With two padding bytes per 66-cell row, that takes the
  tile allocation from 43,560 to 48,048 bytes per chunk: **+112,200 bytes**
  (109.6 KiB) across 25. This excludes hash tables, jobs and rendering data.
- The two packed RGBA8 textures consume 131,072 bytes each, up from
  64,768 each. The 344×182 menu adds a 250,432-byte pixel buffer and
  one UI entity. The 24 additional image handles cover that panel and
  23 new item icons. Byte counts here describe pixel payloads and exclude
  texture alignment, staging and allocator overhead.

**Uncertainty.** Tables compare one completed baseline run with one
completed final run per route on a single desktop. An incomplete cached
baseline run was discarded and the binary rebuilt before collecting the
baseline. Separate development runs varied: for example the wake camera
GPU median was 0.3133 and 0.3208 ms on two earlier builds. No confidence
interval or causal speedup follows from these small differences. CPU
timings used no allocation profiler. The soak samples one settled point
per lap and does not bound memory for an indefinitely expanding settlement.

## Reproduce

For the baseline, run `normal`, `soak` and `rendering_cpu_baseline` from
`5188bb1` with the same hardware and profile. Use a fresh output root for
each revision. The game needs a working window system for these captures.

```sh
cargo build --release --locked --features debug-tools
out=$(mktemp -d)
for mode in normal build build-small build-large layers soak; do
    MINICRAFT_CAPTURE="$out/$mode" MINICRAFT_PLAY="$mode" \
        target/release/minicraft-rust-edition >"$out/$mode.log" 2>&1 || exit 1
done
```

The capture directory for each mode must be empty or absent. Logs contain
`sample,tick,interval_ms,camera_cpu_ms,camera_gpu_ms,shadows_gpu_ms`,
`arrival` and `resident` in µs, and the resource checkpoints. To reproduce
the checks and opt-in measurements:

```sh
cargo fmt --check
for features in '--no-default-features' '' '--features debug-tools'; do
    cargo clippy --locked --all-targets $features -- -D warnings
    cargo test --locked $features
done
cargo test --release --locked --features debug-tools -- \
    --ignored --nocapture --test-threads=1
```

Formatting and all three Clippy runs passed. The generator, default and
debug configurations passed 16, 118 and 124 tests respectively. All 15
opt-in release checks passed, including GPU particle simulation and
occlusion, GI comparison, offscreen ray-query shadows/reflections,
the native triangle hit/miss check and the benchmarks. The default
development binary ran for a seven-second smoke test. The optimized
debug build completed all six replay modes without warnings or errors.

**Limits.** Interaction uses a keyboard. No complete gamepad flow, disk
save, combat, farming or multiplayer was added. Crafting is immediate:
smelting consumes wood per batch and has no production queue. The checks
include simulated developer input capture, scripted gameplay and a
recipe reachability test. They do not cover a manual egui session, a
full unaided progression run, or a visual comparison of the furnished
room in hardware ray-query mode.
