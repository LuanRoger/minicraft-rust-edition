# Equipped tools, surface footsteps and player shadows

Baseline: local `7e7efb8` with the motion replay added. The comparisons
below are native Vulkan captures, **baseline above, revised below**, with
no sprite substitutions or retouching. The route uses the existing artwork,
inventory, collision, streaming, harvesting, effect pool and shadow pass.

## Which tool actually struck?

![Five live swings with the corresponding belt below each crop](tools.png)

Left to right: starter axe, iron axe, starter pick, iron pick and gem pick.
The starter art is labeled `stone_axe` and `stone_pickaxe` in the local
[item registry](../../../src/player/gameplay/items.rs). The hotbar was right.
`Target::at` identifies a required tool family using its starter item;
`Target::needs` accepts upgrades. Power and wear came from the held stack,
but the swing renderer used `target.tool`. That also explains why the
wrong sprite persisted after the resource disappeared.

[The strike](../../../src/player/gameplay.rs) now records the item that
actually spent durability. A successful swing holds its cell, item and age
for 0.23 s. Switching slots cannot repaint an impact already in progress.
The next successful strike uses the new equipment. Hand gathering has no
tool. Failed actions don't create a swing. The renderer still uses the
existing `Art::sprite` handles, horizontal flip toward the left, offset for
vertical strikes and pixel-rounded lift. No second tier table, inventory
mutation, recipe change or new tool texture.

![Iron pick left, right, up and down](directions.png)

The first strip uses actual keyboard strikes at ticks 26, 53, 86, 113
and 142, captured one tick later with the belt cropped from that same
frame. The second uses ticks 1413/1453/1493/1533. Equipment is supplied by
the fixture. Tests also switch slots **between** a strike and its draw,
checking the actual sprite handle, wear, mirroring, offset and expiry.

## Ground contact

![Walking on grass, after flooring and after removal](walk.png)

Walking at ticks 241/371/501: same stride, feet at (69,56), same camera
relative to the player. The old code saw grass under the floor and treated
every feature as vegetation, emitting **five** chips instead of two.

![Sprint entering and leaving a four-tile strip](run.png)

Sprint at ticks 870/900/916/932. The four planks start at global x=0,
the boundary between chunks −1 and 0. Player x in world pixels:
−30, 20, 47, 73. The normal walk also crosses this seam. Debris thrown on
grass finishes its existing 0.32 s arc; new debris stops on the floor.

![Same crossing after keyboard placement and recovery](edits.png)

Here both frames are revised: **Space** placed a plank on the left;
**X** recovered it on the right. The replay asserts each edit on the
live stream, then walks to the same position (ticks 1608/1678).

[Effects::step](../../../src/player/gameplay/effects.rs) still uses distance
and the live tile under the rounded feet. It updates stride history even
on silent surfaces. This avoids caching stale material IDs across edits.
Swimming and entry/exit splashes take precedence. The existing Z ordering
keeps chips beneath opaque player pixels.

| Effective surface | Feedback per step |
| --- | --- |
| Grass, sand | Two green or sandy chips; existing wet-soil blue when saturated |
| Walkable vegetation | Five chips, using the underlying palette |
| Planks, ruin floors, paid thresholds, stairs | Quiet, including on wet ground |
| Open door on natural ground | Normal underlying terrain |
| Dirt, ash | Two muted dust chips |
| Obsidian | Quiet solid surface |
| Sky clouds, lava | Two pale or hot chips respectively |
| Shallow/deep water | Existing wakes, four droplets, ten on transitions |
| Rock, void | No debris; normally impassable |

There is no independent stone or brick floor item in this checkout.
Masonry is a solid wall. The plank sheet has a block pattern and also
serves ruin floors. No new floor type was introduced.

## Pose and projection

![East: narrow stride, extended stride, idle at 08:00](east.png)

East at 08:00, ticks 559, 565 and 580. The idle pose returns to the
narrow side frame. Sprint uses the same distance-driven cycle at a higher
cadence.

![West then north, two poses each](west.png)

West and north at 08:00 (609/615 and 659/665). West mirrors the side frame.
North and south use mirrored halves of their respective strides.

![South at 17:00, then swimming and back on land at 08:00](south.png)

South at 17:00 (709/715), followed by swimming and shore exit at 08:00
(1290/1385). Swimming and hidden players still omit the caster. The morning
and evening projections point in different directions.

![Projected coverage diagnostic, east and west](shadows.png)

Coverage view at 17:00. East ticks **759 → 765** and west **809 → 815**
are six ticks (100 ms) apart within each pair. The camera follows the feet.
Thresholding all three RGB channels at 128 in the east crop
`[556,724) × [288,476)` gives **zero** changed white-mask pixels before
and **912** after. This excludes the green footsteps. The west crop also
shows a chip overlapping the diagnostic, so it is a visual check only.

The old [shadow assets](../../../src/rendering/reflection/shadows/assets.rs)
read just the upper-left 16×16 skin. The mesh already had the correct pose
in `MeshTag`. PostUpdate now reads that tag after the player draw system.
The two frame bits and mirror bit select the same source alpha, ignoring
damage tint. All four frames end at row 14. The shared foot pivot stays at
(8,14.5) in sheet coordinates. The existing sky projection still controls
reach, softness, sunlight and moonlight.

Seven extra padded RG8 slices store the remaining frame/mirror combinations,
including proximity. This adds **8,064 bytes** to the GPU mask array and
1,792 bytes of source alpha. The reserved player instance gets its mask
index through the spare player uniform component. Shape settings remain
shared. A regression test verifies the static scene `Arc` survives a pose
change, which is the cache key for the caster buffer.

The visible tool is an independent 8×8 sprite. During a swing,
[the HUD artwork](../../../src/player/gameplay/hud.rs) supplies 64 alpha
bits, already mirrored, and the effect supplies the actual offset. One
extra 16-byte uniform vector carries both. The [projected shader](../../../src/shaders/shadows/projected.wgsl)
unions that footprint with the player at 45% of the projection distance.
This approximates hand height; the tool has no modeled depth or separate
penumbra. Only the limbs drawn in the source frames move. No interpolated
skeleton or bespoke attack body was added.

Reusing the first frame failed the coverage check. Mirroring that single
mask could not recover the 33 differing alpha texels between side poses.
Prebaking the small set of land masks keeps the existing nearest-texel
sampling and avoids dynamic texture writes. A separate tool caster would
need another instance and independent anchor. The chosen approach keeps
one shadow draw, the existing sprite pool and no per-frame asset creation.

## Measurements

Ryzen 7 5700X, RTX 5060, NVIDIA 620.85.02 Vulkan, Linux, Rust 1.100.1,
Bevy 0.20.1. Release `debug-tools`, 1280×720, seed 42, 64² chunks, 25
resident, fixed 60 Hz simulation. Three process launches per build. The
timed window is ticks 970–1199, repeated running across the floor and
signed seam, default zoom, no screenshot readbacks. Streaming can hold
the input tick until the neighborhood is ready. All frame intervals,
including repeated ticks, are retained: 724 before and 726 after.

[Raw samples](timings.csv). Pooled median / nearest-rank p95 in **ms**:

| Measurement | Baseline | Revised |
| --- | ---: | ---: |
| Application sample interval | 1.085792 / 1.380499 | 1.085011 / 1.387953 |
| Camera CPU span | 0.239406 / 0.286325 | 0.241851 / 0.285483 |
| Camera GPU span | 0.304384 / 0.331264 | 0.300288 / 0.325888 |
| Object shadows GPU | 0.014336 / 0.015360 | 0.014336 / 0.015616 |

The shadow median stayed at 14.336 µs; p95 rose 0.256 µs. Camera CPU
medians ranged from 0.237–0.244 ms before and 0.236–0.254 ms after.
The small pooled changes are within run variation. No material slowdown
was evident. The interval includes scheduling; camera spans do not isolate
gameplay CPU, and the GPU columns should not be added. The window includes
fewer footstep sprites and does not time continuous tool strikes. No claim
about other GPUs or isolated instruction cost.

## Reproduction and checks

Use [the motion fixture](../../../src/debug/capture/motion.rs). For a new
baseline, apply just `src/debug/capture.rs`, `src/debug/capture/play.rs`
and `src/debug/capture/motion.rs` to `7e7efb8` in a separate checkout.
Use separate Cargo target directories. The fixture pauses weather once
the world is resident. Initial weather phase, streaming waits, water and
particle timing can vary slightly. The comparisons use fixed pose ticks,
not an assumption of full-frame bit identity.

```sh
cargo fmt --check
for flags in '--no-default-features' '' '--features debug-tools'; do
    cargo clippy --locked --all-targets $flags -- -D warnings
    cargo test --locked $flags
done
cargo test --release --locked --features debug-tools -- --ignored --nocapture --test-threads=1
cargo build --release --locked --features debug-tools
root=$(mktemp -d)
for mode in motion normal build layers construction soak; do
    MINICRAFT_PLAY="$mode" MINICRAFT_CAPTURE="$root/$mode" \
        target/release/minicraft-rust-edition >"$root/$mode.log" 2>&1 || exit 1
done
```

Formatting and all three Clippy configurations passed. Automated tests:
16 generator-only, 124 default, 130 debug-tools, plus 16 native release
opt-ins including offscreen projection, ray queries and uploads. The
default release game ran for seven seconds. All six listed replays completed,
including 500 transitions in the soak (zero pending tasks at lap 50).
The construction transparency check still found zero changed pixels in
openings on terrain and floors. The route supplies tools and accelerates
travel. Crafting and discovery are covered by the gameplay tests and build
replay; the motion route does not craft each tier from scratch. Surface
palette tests cover underground terrain and clouds; full walking strips
were captured on the Surface only. No manual egui or second-vendor test.
