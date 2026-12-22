# Terrain preview

`world::generate` takes immutable settings and signed chunk coordinates.
Each 64 × 64 chunk retains one neighbor ring. Within each row, elevation,
terrain and optional plants occupy separate contiguous arrays in one chunk
allocation. `Chunk::tile` returns a `Tile` value. A plant candidate in the
margin can require a ground sample outside the stored ring; only those
samples are computed on demand. Overlapping margins use global coordinates
and remain independent of which chunks have loaded.

The default seed is 42. OpenSimplex2 domain warping at frequency 0.012 and
amplitude 12 precedes four octaves of OpenSimplex2 fBm at frequency 0.021,
lacunarity 2 and gain 0.5. The fixed mapping `(noise + 1) / 2` is clamped to
the unit interval. These settings are provisional.

### Generator input limits

`world::generate` returns `Result<Chunk, GenerationError>` and checks inputs
before allocating or sampling. F3 uses the same bounds.

| Input | Accepted values |
|---|---|
| Seed | `−2,147,483,648` through `2,147,483,643` inclusive (`i32::MAX - 4` leaves room for the four fBm seed increments) |
| Chunk X and Y | `−1,000,000` through `1,000,000` inclusive per axis |
| Noise and warp frequencies | `0.0` through `0.1` |
| Warp strength | `0.0` through `64.0` |
| Vegetation density | `0.0` through `2.0` |
| Terrain thresholds | In `[0, 1]`, in nondecreasing order; equal thresholds are allowed |

The coordinate and frequency caps leave room for signed tile arithmetic,
neighbor samples, and FastNoiseLite's internal lattice indices at the
highest octave. The game camera stops two chunks inside the generation
limits so the full 5 × 5 region fits. These are arithmetic bounds, not a
guarantee of visual precision: `f32` stops reliably distinguishing adjacent
integer positions beyond `2²⁴`. This happens at roughly 16,384 chunks for
render-space pixels and 262,144 chunks for generation-space tiles; visible
degradation can occur earlier.

Vegetation uses a separate seed for a low-frequency forest field and a
coordinate hash for placement. Trees grow on grass and cacti on sand.
Only local priority minima in a 3 × 3 neighborhood can become trees or
cacti. This enforces one tile of separation across chunk boundaries without
maintaining a shared list of Poisson disk samples. Ferns, daisies and poppies
can fill gaps. All plants require matching ground on the four cardinal sides.
The density slider scales candidate probabilities; doubling it does not
guarantee twice as many plants. Zero disables placement.

`src/streaming.rs` keeps a 5 × 5 region around the camera, scheduling up to four
tasks in order of distance to chunk centers. Each worker generates the data
and packs a tile texture. The main thread retains the world data and spawns
one terrain entity per chunk with a shared rectangle mesh and Bevy's
`TilemapChunkMaterial`. Regeneration drops pending handles and removes loaded
chunks. Streaming skips eviction and scheduling once the region is complete
until the camera crosses a chunk boundary or settings change.
The F2 performance panel reports the last, mean and peak generation times
over up to 128 applied chunks for the active settings. The timings exclude
tile selection, task scheduling and GPU upload. The generated count in F3
is cumulative for the session.

`src/rendering/transitions.rs` assembles each 16 × 16 tile from four 8 × 8 quadrants
using the supplied Minicraft+ PNGs. The 24 × 24 border sheets provide edges
and outside corners. Rock uses an additional sheet for inside corners.
Rock connectivity is an eight-bit mask starting at east and proceeding
counterclockwise. A diagonal requires both adjacent sides. The 47 resulting
masks select the existing shaded quadrants; diagonal contact alone never
joins rocks. Mixed shorelines retain their layered rules. Only sand edges
use packed orientation flags: the right edge mirrors the left and the
bottom row rotates the top row 180°. Both dirt and grass backgrounds are
tested pixel-for-pixel against the full sheets.
Water borders reveal sand or grass, and sand borders reveal grass. Other
cutouts show dirt. Plant sprites are composited onto their ground sprites
once when the tileset loads, so they use the same chunk mesh. Elevation
view skips plants and the water layer. The shader selects from eight water
frames at six frames per second by default. Sheet names and sizes are fixed
for this pack; the renderer does not parse arbitrary resource pack metadata.

The [Bevy tilemap example](https://bevy.org/examples/2d-rendering/tilemap-chunk/)
uses editable tile records. Our terrain is static until regeneration, so
we use Bevy's `PackedTileData` and `make_chunk_tile_data_image` directly
and request `RenderAssetUsages::RENDER_WORLD` for each packed image.
The engine can release CPU pixel storage after extraction. The shared
tileset also uses render-only storage. Future edits should regenerate
affected textures, including neighboring chunks when edge data changes.
F2 shows live chunk image and tilemap material counts from Bevy's asset
stores. At a settled 25-chunk view, expect 25 of each, plus the shared atlas
and mesh. Counts can briefly exceed the settled values while Bevy processes
dropped handles. These counts do not measure driver allocations or VRAM.

### Water depth

Workers derive a two-channel `Rg8Unorm` image from the same chunk as the
packed tiles. R is the exact shallow/deep water mask. G holds
`clamp((thresholds[1] - elevation) / 0.30, 0, 1)` for water and zero on
land. The render-only image includes a one-tile halo on every side. The
shader loads the mask by integer cell and bilinearly samples depth between
tile centers, so bordering chunks use identical samples at the seam.

The terrain pass hides wet quadrants but keeps their packed indices. A
child mesh with `WaterMaterial` reuses the rectangle, tile indices and
atlas and discards dry cells. For cutouts on the border sheet, zero alpha
marks land whose RGB the water shader returns unchanged. The shader mixes
the supplied sand texture into nine depth bands, fading out the sandy bed
at depth 0.625. This simulates transmission in the shader; it needs no
scene-color copy. The existing water frames supply animated flecks and the
border art supplies the darker rim. The child and its field follow their
parent through streaming and regeneration. Dry chunks and elevation view
require no water resources. F2 reports the number of live water materials.

### Water motion

`water.wesl` samples three directional sine waves at the center of each
logical world pixel. Their default wavelengths are 58, 33 and 17 pixels;
their rates are 0.21, 0.32 and 0.46 cycles per second. Their analytic
gradients produce one surface normal. A top-down view vector and directional
light produce discrete specular glints, with roughness controlling their width.
The camera and chunk origin do not enter the phase calculation.

The shader uses Bevy's shared `globals.time`, optionally rounded down to
12 or 24 steps per second. The wave rates complete whole cycles in the
default one-hour clock period. Atlas frame zero keeps its original four
indices and the other seven frames occupy the last 28 layers. Animation
requires no CPU texture writes. Only changes to `WaterSettings` update the
uniforms on existing materials; newly streamed chunks use the same resource.
F3 exposes these controls independently of the generator draft. Angles
increase counterclockwise from east. Speed zero selects the time-zero pose.

### Presentation

The camera retains fractional motion and rounds its displayed position.
Direct mode maps one world pixel to one physical pixel. Both modes align
the world origin to a pixel boundary on odd-sized windows to avoid sampling
mirrored textures at texel boundaries. Very wide direct views over 4096 pixels may show the edge of
the loaded region. Floating-point precision limits travel far from the origin.

By default, pixel-grid mode renders the terrain camera to an adaptive nearest-filtered
target. A second camera presents the sprite on a separate layer. The
integer scale is based on a 480 × 270 reference size, with a minimum of 1×.
The target grows or shrinks to cover the physical window, changing the
visible terrain area instead of adding black bars. Target dimensions are
rounded up to even numbers for pixel alignment, so fewer than two scaled
pixels per axis are cropped. Egui stays on the window camera.
Pass `--direct` to use direct rendering instead.

F3 draws a north-up 192 × 192 preview of the nine central loaded chunks.
Each pixel represents one terrain type or a linear grayscale elevation;
unloaded chunks appear dark. The texture updates on a change of center,
preview mode or resident chunk entity, including replacements after
regeneration. No extra chunks are requested. The displayed CPU time covers
drawing and queuing the egui texture update, excluding GPU work.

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
app with `AssetPlugin` active. The asset lifetime test crosses eight chunks
and returns, regenerates twice, and verifies that retired images and materials
are freed while the shared mesh and atlas survive. The packed terrain tiles
are tested separately. See [the benchmark baseline](benchmarks.md)
for release measurements.

For an interactive check, cross the origin and several 1024-pixel boundaries
in both directions. Return to the starting area and compare shorelines.
Check that the loaded count settles at 25. Toggle F3, edit the seed with the
keyboard, and confirm the camera stays still while typing. Regenerate while
moving and verify that switching back to the original settings restores the
same terrain.
