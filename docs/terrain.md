# Terrain preview

`src/world.rs` takes immutable settings and signed chunk coordinates. A chunk
contains 64 × 64 tiles plus two rings of padding. Each tile stores
elevation, terrain and an optional plant. The outer ring supplies ground
neighbors for plant placement in the inner ring. Adjacent chunks sample the same global coordinates in
their overlapping margins, so a shoreline can be drawn before its neighbor loads.

The default seed is 42. OpenSimplex2 domain warping at frequency 0.012 and
amplitude 12 precedes four octaves of OpenSimplex2 fBm at frequency 0.021,
lacunarity 2 and gain 0.5. The fixed mapping `(noise + 1) / 2` is clamped to
the unit interval. These settings are provisional.

Vegetation uses a separate seed for a low-frequency forest field and a
coordinate hash for placement. Trees grow on grass and cacti on sand.
Only local priority minima in a 3 × 3 neighborhood can become trees or
cacti. This enforces one tile of separation across chunk boundaries without
maintaining a shared list of Poisson disk samples. Ferns, daisies and poppies
can fill gaps. All plants require matching ground on the four cardinal sides.
The density slider scales candidate probabilities; doubling it does not
guarantee twice as many plants. Zero disables placement.

`src/main.rs` keeps a 5 × 5 region around the camera, scheduling up to four
tasks in order of distance to chunk centers. Each worker generates the data
and prepares tile indices. The main thread retains the data and spawns one Bevy `TilemapChunk`
per chunk. Regeneration drops pending handles and removes loaded chunks.
The F2 performance panel reports the last, mean and peak generation times
over up to 128 applied chunks for the active settings. The timings exclude
tile selection, task scheduling and GPU upload. The generated count in F3
is cumulative for the session.

`src/rendering.rs` assembles each 16 × 16 tile from four 8 × 8 quadrants
using the supplied Minicraft+ PNGs. The 24 × 24 border sheets provide edges
and outside corners. Rock uses an additional sheet for inside corners.
Water borders reveal sand or grass, and sand borders reveal grass. Other
cutouts show dirt. Plant sprites are composited onto their ground sprites
once when the tileset loads, so they use the same chunk mesh. Elevation
view skips all plant sprites. Both water depths connect, with a darker
tint for deep water. The shared texture array cycles through eight water
frames at six frames per second. Sheet names, sizes and timing are fixed
for this pack; the renderer does not parse arbitrary resource pack metadata.

The camera retains fractional motion and rounds
its displayed position. Very wide views over 4096 pixels may show the edge of
the loaded region. Floating-point precision limits travel far from the origin.

## Validation

```sh
cargo fmt --check
cargo test --locked --no-default-features
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features debug-tools -- -D warnings
cargo test --locked
cargo test --locked --features debug-tools
```

The generator-only test run needs no Bevy or graphics libraries. The full
test runs exercise the streaming and regeneration systems in a headless Bevy
app and test the packed terrain tiles separately. See [the benchmark baseline](benchmarks.md)
for release measurements.

For an interactive check, cross the origin and several 1024-pixel boundaries
in both directions. Return to the starting area and compare shorelines.
Check that the loaded count settles at 25. Toggle F3, edit the seed with the
keyboard, and confirm the camera stays still while typing. Regenerate while
moving and verify that switching back to the original settings restores the
same terrain.
