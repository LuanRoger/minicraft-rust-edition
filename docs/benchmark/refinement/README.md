# Construction rendering and inventory

This experiment starts from the **local** [Crafting & Building](../building/README.md)
implementation, including its uncommitted gameplay, art integration, recipes and
replays. `5188bb1` predates that baseline. The local Minicraft+ checkout
(`65420db4`) was a design reference for directional rails and door states.
The runtime uses the existing licensed sheets; no image file or submodule was replaced.

## Playing

![Pack at logical resolution](native-pack.png)
![Chest at logical resolution](native-storage.png)

| Context | Action |
| --- | --- |
| World | 1–6 hotbar, E or Tab pack, C hand craft, R interact, arrows aim, Space use/place, X recover |
| Pack | WASD or arrows select, M then M/Enter swap, Esc cancel, Q drop one, Enter equip and close |
| Pack or active storage side | H puts the smaller half in the first empty slot on that side. The selected stack keeps the odd unit. Full grid, singleton or pending swap: no split. T sorts by registry order and merges partial stacks. Pack sorting leaves the first row alone. |
| Chest | Tab switches sides, Enter transfers as much as fits, Space transfers one. G deposits item types already present, V deposits all eligible stacks. Both always go from pack to chest, skipping hotbar and tools. Esc closes. |
| Craft | W/S choose, Tab category, A/D quantity, M maximum, Enter craft. Some intermediate quantities can be impossible even though the maximum fits. |

The pack is 6×4 including the belt, storage 6×6. [Inventory](../../../src/player/gameplay/items.rs)
uses fixed arrays and a single limit function. Raw and processed materials,
planks/floors, walls, doors, fences and torches stack to 99. Apples and bread
stack to 30. Beds, chests, lanterns and stations stack to 10; lanterns are
reusable furnishings. Every axe and pick retains individual wear. Storage is
session-only, keyed by layer and tile. Empty the chest before recovering it.

Stacks stay `u8`; totals and batch counts use `u16` (2,376 pack or 3,564
chest units). [Crafting](../../../src/player/gameplay/crafting.rs) checks
products, consumes smallest stacks first on a copy, inserts stack-sized output
pieces, and commits only on complete success. To find the maximum, start at
the ingredient and absolute output bounds. Simulate consumption, then count
free output room. If it falls short, skip straight to the largest quantity
that room could hold. Consuming fewer inputs cannot free more room, and the
registry rejects recipes consuming their own output. This preserves cases
such as two wood in the last slot: one split fails, two succeed. Tests compare
with exhaustive search across all recipes and fragmented layouts.

The HUD keeps the nearest-sampled Bevy panels, 8-pixel type, existing digit
sheet and integer scaling. Two digits sit on a dark patch. Focus shows limits,
use, tool power and remaining uses. Panel images redraw on state changes;
the menu allocation is 344×228 and the pack 268×216, up from 344×182
and 202×141. No egui dependency in player controls.

| Screen | Scale | Examples |
| --- | ---: | --- |
| 480×270 | 1 | [Belt](native-belt.png) · [396 batches, 1,584 planks](native-batch.png) |
| 640×360 | 1 | [Pack](small-pack.png) · [Storage](small-storage.png) |
| 1280×720 | 2 | [Pack](medium-pack.png) · [Storage](medium-storage.png) |
| 1920×1080 | 4 | [Pack](large-pack.png) · [Storage](large-storage.png) |

## What changed on screen

| Baseline | Revised |
| --- | --- |
| ![Old joins](before-joins.png) | ![New joins](joins.png) |
| ![Old substrate](before-objects.png) | ![New substrate](objects.png) |
| ![Old morning](before-morning.png) | ![New morning](morning.png) |
| ![Old furniture](before-furniture.png) | ![New furniture](furniture.png) |

**Joins.** The north/south conversion and the 256 raw neighborhoods were
already selecting the expected quadrant indices. The [atlas](../../../src/rendering/atlas.rs)
mixed the standalone wall art into a 24×24 border and used a repeated corner
pixel for the missing diagonal. Both wall types now take their field from
the border center. Inside corners miter adjacent bands. The floor closes
with one outline pixel. Vertical fence art was mostly behind the post:
the south rail now shows below row ten. Horizontal rails and the cap retain
their source pixels. Different wall materials retain a visible boundary;
doors join both, but a door on bare ground no longer implies paid flooring.
An open door's source is entirely opaque, so the atlas cuts a passage inside
the arch at load time. No transparency key is applied to unrelated art.

**Ground.** Previously a construction replaced the surface rank byte with a
base material. Transparent pixels then got an unrotated quadrant with the
object's classification. Placement also changed the decoration competition
and wetness eligibility. [Tile preparation](../../../src/rendering/transitions.rs)
now preserves the original terrain or connected floor, the slope, rank,
decoration, orientation and moisture flags. Bits 0–8 of the index address
the substrate; bits 9–15 select the upright overlay relative to 256 (zero
means none). The final layer, lantern 383, uses all seven bits. Further growth
needs a packing review. The [shader](../../../src/shaders/terrain.wesl)
tests overlay alpha before choosing the transform, color, relief and material.
Both atlases remain 256 physical slices of 8×16, 131,072 bytes each. The
particle occluder decodes the same overlay without rotating it with the grass.
Chunk images remain 128 KiB each; no new tile entities, passes or chunk tasks.

**Fixed comparison.** Seed 42, plot (−4, 3) across zero, 1280×720, noon,
paused time, particles, local emission, local lights and object shadows off.
Compare [ground](ground.png), [placed](objects.png) and [removed](removed.png).
The two rows cover fence, torch, lantern, both beds, chest, all six stations
and open door. [check.py](check.py) checks every 2×2 displayed block under
transparent texels, including the intended arch cutout. Baseline: **7,876**
changed display pixels on natural ground and **616** on paid floor; revised:
**zero on both**. Removal restores the entire frame. The test includes the
intended openings even where old artwork was opaque. Separate Rust coverage
compares packed ground bytes across a generated chunk and checks color alpha,
relief coverage and rail endpoints in all 256 neighborhoods for four materials.
This fixture samples a grassy shore; it does not prove identical shaded pixels
in every biome or under changing light.

**Shadows.** Isolated rock domes under walls and swaying fern silhouettes
under furnishings came from proxy selection. [Shore](../../../src/rendering/reflection.rs)
now samples the signed margin for exposed wall/closed-door faces and connected
fence rails. Wall faces share a 19-pixel slab and edge contact. The projected
pass sweeps the post and two rail heights. Furniture masks use source alpha,
feet and receiver heights (beds 5, chest and anvil 9, dye vat 10, bench 11,
oven and loom 13, furnace 15). Both beds share geometry. Opening the door removes
its solid proxy and exposes adjacent faces. Local light, GI and rain use the
revised dimensions. Shadow masks grow from 8 to 18 padded 24×24 RG8 slices
(+11,520 bytes). Static instances still use 16 bytes each and share a draw.

[Noon](noon.png) · [Sunset](sunset.png) · [Closed at midnight](closed.png) ·
[Open at midnight](open.png) · [Hardware water](hardware.png) · [Dense](dense.png)

The local renderer exposes **projected object shadows** and **hardware ray
queries for water reflections**. There is no selectable ray-query object
shadow backend in this checkout. The hardware route uses the revised proxy
sizes with the existing crossed planes. It does not trace per-pixel furniture
or rails. Local blockers remain bounded cylinders (eight per shadowed light);
GI is planar and approximate. Lamps emit light without a solid shadow proxy.
The projected fence shape is analytic; its diagnostic alpha mask shows the
post. The door opens as a passage, with no moving leaf or jamb collider.

## Cost

Ryzen 7 5700X, 16 GiB, RTX 5060, NVIDIA 620.85.02 Vulkan, Linux,
Rust 1.100.1, Bevy 0.20.1. Optimized `debug-tools`, seed 42, default
generation, 64² chunks, 25 resident. Same inputs, median / nearest-rank
p95. One machine and short runs; no confidence intervals. Scheduling and
GPU clock changes can exceed the small differences. The snapshot build
shared a Cargo target directory; a stale executable was detected by the
pixel comparison and discarded. The final run used a freshly linked private
copy and passed the comparison before timing the remaining replays.

| CPU work | Before | After |
| --- | ---: | ---: |
| Journal place + remove, µs | 0.30 / 0.32 | 0.24 / 0.26 |
| Edited tiles + Shore + Sites, µs | 716.55 / 798.95 | 661.85 / 674.75 |
| Same, 2,801 structures, µs | 693.21 / 699.10 | 677.33 / 690.03 |
| Twelve bench maxima, µs | 0.300 / 0.365 | 0.229 / 0.320 |
| Copy two inventories and merge eight wood, ns | 28.42 / 30.37 | 38.79 / 48.14 |

The [chunk workloads](../../../src/rendering_benchmarks.rs) warm ten times,
then time 60 invocations, excluding drop, GUI and upload. The dense worker
fixture cycles through lamps, chests, walls and floors in chunk (0,0).
The first local pre-edit run supplied the first four rows. A later snapshot
rerun measured 763 / 1,102 µs dense, illustrating variance. Final tile
creation + Vulkan upload alone took 45.39 / 47.38 µs. The [inventory
benchmarks](../../../src/player/gameplay/tests.rs) time 101 groups of 1,000
availability sweeps or 10,000 transfers. Transfer was backported to the
snapshot using its 12-slot Bag for the destination. Both merge into slot 11
with one wood there, stone elsewhere. Larger copies are included. These are
costs of individual operations, not input latency.

1280×720 native replays, milliseconds. Camera GPU timestamps cover camera
rendering. The shadow column uses `render/object_shadows/elapsed_gpu`.
Wall time measures consecutive application samples including scheduling;
do not sum these columns or infer FPS from a subsystem.

| Scene / frames | Camera GPU before → after | Shadow GPU before → after | Wall time before → after |
| --- | --- | --- | --- |
| Morning 160–209 | .2524/.2767 → .2435/.2458 | .0210/.0241 → .0230/.0233 | 1.172/1.553 → .961/1.109 |
| Dense 410–459 | .2893/.3036 → .2847/.2883 | .0694/.0707 → .0896/.0906 | 1.075/1.321 → 1.017/1.181 |
| Cottage day 203–232 | .2977/.3246 → .3000/.3085 | .0193/.0223 → .0212/.0238 | 1.205/1.466 → 1.125/1.400 |
| Night 255–284 | .3005/.3182 → .3032/.3182 | .0189/.0220 → .0210/.0236 | 1.145/1.459 → 1.124/1.380 |
| Furnace 319–348 | .3158/.3315 → .3205/.3251 | .0125/.0154 → .0131/.0136 | 1.248/1.510 → 1.107/1.294 |
| Rain 443–472 | .3465/.3694 → .3465/.3548 | .0125/.0156 → .0128/.0141 | 1.227/1.564 → 1.106/1.484 |
| Normal, HUD hidden 2280–2379 | .3241/.3302 → .3117/.3159 | .0100/.0105 → .0092/.0092 | 1.276/1.502 → 1.151/1.371 |
| Normal, pack open 2400–2499 | .3502/.3735 → .3324/.3379 | .0100/.0110 → .0092/.0095 | 1.372/1.696 → 1.194/1.511 |

The dense replay adds 921 structures over a 49×29 area, hardware water on.
Its projected pass costs **20.2 µs more** at the median. The script times
settled frames, excluding mass placement. The paused pack comparison includes
the entire camera; it measures a cached panel, not the cost of rasterizing
new text. The revised pack adds about 21 µs relative to its hidden control.

## Verification and reproduction

Use fresh empty directories. For paired work use separate target directories
and the same [fixture](../../../src/debug/capture/construction.rs) on each
revision. The baseline is the previous local implementation described above;
the paired images are included here.

```sh
cargo fmt --check
for flags in '--no-default-features' '' '--features debug-tools'; do
    cargo clippy --locked --all-targets $flags -- -D warnings
    cargo test --locked $flags
done
cargo test --release --locked --features debug-tools -- --ignored --nocapture --test-threads=1
cargo build --release --locked --features debug-tools
out=$(mktemp -d)
for mode in construction inventory-native inventory-small inventory inventory-large \
            build build-small build-large normal layers soak; do
    MINICRAFT_CAPTURE="$out/$mode" MINICRAFT_PLAY="$mode" \
        target/release/minicraft-rust-edition >"$out/$mode.log" 2>&1 || exit 1
done
uv run --with pillow python docs/benchmark/refinement/check.py "$out/construction"
```

Formatting and all three Clippy configurations passed. Tests passed:
16 generator-only, 121 default, 127 debug-tools, plus 16 release opt-ins
including Vulkan projection, ray queries and uploads. Keyboard fixtures
cover the 24-slot pack, deposits, split, transfer and batch display; Rust
tests check quantities, conservation, wear, full slots and maximum feasibility.
All eleven listed Vulkan replays completed, including the normal harvesting
and wake route, three cottage sizes, the six-layer tour and 500-transition
soak. At lap 50: 378 entities, 106 image handles, 25 materials of each
chunk type, zero pending tasks and 629,384 KiB process RSS. The default
release game also ran for seven seconds. Replays use supplied materials,
accelerated travel and scripted weather.
No manual egui session, gamepad test, unaided progression run or second
GPU vendor was tested.
