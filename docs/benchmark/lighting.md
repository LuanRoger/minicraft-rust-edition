# Lighting Phase 0 — before celestial lighting

Reference: `199e855`, default world settings, seed **42**. This is the
unlit terrain and existing water renderer, before a world clock. Use it to
calibrate noon. No lighting pass or new dependency is active.

## Reproduction

Use a 1050 × 730 physical window, FIFO, 2× nearest presentation, default
Environment reflections, debug panels closed. The even world target is
526 × 366; compare that image before the window crops two physical pixels
per axis. Coordinates below are world pixels, +Y north, 16 pixels per tile.
Keep the radius at two chunks (25 resident, four pending tasks maximum).

For timing, replace `move_camera` in the Update chain with this motion
before `fit_floor` and `stream_chunks`. Use `t = Time<Real>::elapsed_secs_f64()`.

```rust
let x = (-480.0 * (t - 5.0).clamp(0.0, 8.0)).round() as f32;
camera.translation = Vec3::new(x, y, 0.0);
```

Run once at `y = -300` (wet start), then `y = 300` (mostly dry start).
Both routes cross mixed terrain. Warm up stationary for five seconds,
then travel west to −3840. Sample real frame deltas for `5.25 <= t < 13`
with normal animation. Capture separately to avoid timing readback.

### Mixed scene on the wet route

Hold **(−1024, −300)** until streaming settles. The camera straddles
chunks (−2, −1) and (−1, −1). For a repeatable check, count just the
interior rectangle of global tiles X = −80…−49, Y = −30…−9 (inclusive).
The generator gives 103 deep water, 145 shallow water, 54 sand, 7 rock
and 395 grass tiles, including 11 oaks, 10 spruces and 6 birches.
At Y = −19, walk east through shallow water at X = −68, a one-tile sand
bank at −67 and open grass at −66. All ground currently uses a flat plane.

Two offscreen spruces at (−47, −25) and (−47, −13) have centers
(−744, −392) and (−744, −200). Their west tile edges are nine pixels
east of the target's right edge (−761). Move east 32 pixels to bring
both tiles fully into view. Use westward shadows here to test offscreen
casters without adding fixtures to the generator.

### Frozen traversal

In `debug-tools`, disable `animate_atlas` (frame zero) and call
`toggle_pause(0.0)` once on the initial water settings. Capture the
terrain camera's image via Bevy `Screenshot`, with the UI excluded.
At Y = −300, compare columns 0…472 at X = 0 with columns 53…525
at X = −53. All 173,118 overlapping RGB pixels matched. After a
detour to X = −5000 and return, all 192,516 pixels matched again.

The lossless traversal clip covers 64 frames at X = −4i for i = 0…63
(24 fps playback). Every frame's overlap with frame zero matched exactly.
This checks camera alignment with animation frozen. Playback speed is
independent of the timed route.

Reference SHA-256 of row-major, top-down RGB8 bytes, without PNG metadata:

| Camera X | SHA-256 |
| ---: | --- |
| 0 | `e899ac4180bab96c0eb6f461fd9ea5ab5e9bf1261313896d1e64f69bd8a72c15` |
| −53 | `cabcf27dd8ae9730613ac8640d7fe49968d7439b58116e5323c6fb1dab604f5f` |
| −1024 | `b80b9f3d53d6779f0a5a8b5db36517db8849dd652fb97ebcf2b1acb995ed4974` |
| −992 | `fe518b96ab78286c3f7888180d15f9681a2fdc9344877bf102dfc60ffaabafbe` |

These hashes identify the current renderer on this device. For later
lighting phases compare aligned overlaps **within each frozen mode**.
Lighting changes and driver differences can change the absolute hashes.
Keep screenshots and clips outside version control.

## Render order and integration constraints

1. Workers build a shared-mesh chunk's 128 × 128 `Rgba16Uint` tile map.
   Each tile references four 8 × 8 layers in the `Rgba8UnormSrgb` atlas.
   `TilemapChunkMaterial` draws land, including plants and rock quadrants.
   These objects have no separate sprite entities. Wet cells are hidden
   in this material. Wet chunks share a 66 × 66 linear `Rgba8Unorm` field
   between floor and surface: wet mask, depth, coast distance, neighbor bits.
2. Optional hardware reflections prepare a snapshot in `PostUpdate`, copy
   it in `ExtractSchedule`, and submit compute in `Render` during
   `RenderSystems::PrepareBindGroups`, before camera rendering.
3. Order −2, layer 2: the terrain camera's child draws submerged sand
   only, into a transparent 534 × 374 `Bgra8UnormSrgb` target. Four
   guard pixels per side support integer refraction. Alpha rejects land.
4. Order −1, layer 0: opaque terrain and water share the world target
   (`Bgra8UnormSrgb`) and Z. Complementary masks determine coverage.
   Water supplies the land cutouts itself, samples the bed or falls back
   to atlas sand, then combines caustics, absorption, reflections, glints
   and shore effects. Light both bed paths once, including the fallback.
   Apply terrain light to the early land return in `water.wesl` too.
5. Order 0, layer 1: a canvas sprite presents the world to the window.
   Egui attaches here. All cameras disable MSAA. `Camera2d` defaults to
   linear tonemapping; no HDR camera or bloom is configured. The two
   8-bit sRGB targets cannot preserve highlights above 1 for later bloom.

Bevy **0.20.1**, wgpu **30.0.2** (`Cargo.lock`). The pinned sprite renderer
provides `SpriteMaterial` and `MaterialExtension2d`. Start with the packed
terrain material for existing vegetation; a sprite extension alone would
miss it. Reuse `Material2d` / `ShaderType` for the floor and surface.
The generator retains elevation on CPU; the water field only encodes wet
depth. Slope lighting needs a separate source for dry elevation.

### Ray queries

Environment uses a fixed sky color with Fresnel weighting. It is also
the unsupported-device fallback. Hardware uses Bevy's device and
`EXPERIMENTAL_RAY_QUERY`, with no software traversal. At this viewport
the optional storage/sample texture is 264 × 184 `Rgba8Unorm` including
alignment slack. Each 8 × 8 compute group tests the resident wet bitset
before tracing one ray per wet 2 × 2 world-pixel cell. The stylized
incident view defaults to 90° azimuth, 20° elevation, 16 tiles of reach.

Two reusable opaque, non-indexed `Float32x3` triangle BLAS shapes use
crossed planes. TLAS instances sit at tile centers in world XY, Z up.
Trees and cacti scale to height 44, exposed rocks 19, banks 4. All use
mask `0xff`; the custom index packs kind and two 10-bit tile residues.
The scene tracks nearby streamed chunks and rebuilds on region or content
changes. A new ray direction alone does not require a rebuild.

For Phase 5, keep scene preparation alive while **either** hardware
consumer needs it. Today `reflection::update` drops the snapshot and
`gpu::dispatch` releases the tracer without a reflection target. Use the
union of required bounds, bypass the wet-only filter for land, and compare
the crossed planes against volume proxies under overhead light.

## Device check and timings

Linux 7.3.8-4-omarchy, Ryzen 7 5700X, GeForce RTX 5060, NVIDIA 620.85.02
Vulkan, Rust 1.100.1. `RenderDevice::features()` included timestamp
queries, timestamps inside encoders and passes, and experimental ray
queries. `RenderAdapter::get_texture_format_features` reported sampling,
render attachment and storage binding for `Rgba8Unorm`, `Rgba16Float`
and `R32Float`, including read/write storage support. Recheck on other
adapters. Only `Rgba8Unorm` was exercised as a reflection storage target.

`cargo test --locked -- --ignored` passed both native tests: triangle
hit/miss and an offscreen tree moving and disappearing. Timed runs use
Environment, so they include no BLAS, TLAS or ray dispatch cost.

### Release measurements, 2026-12-22

One `--release --locked` run per configuration and route. Each generated
45 chunks including warmup. Values are median / p95 (sorted indices
`n/2` and `floor(0.95n)`). Frame intervals include FIFO pacing.

| Start | Default frames | Default ms | Debug-tools frames | Debug-tools ms |
| --- | ---: | ---: | ---: | ---: |
| Wet | 929 | 8.333 / 8.454 | 930 | 8.332 / 8.484 |
| Dry | 930 | 8.333 / 8.501 | 930 | 8.336 / 8.450 |

For `debug-tools`, group new `render/main_opaque_pass_2d/elapsed_cpu`
and `elapsed_gpu` measurements by timestamp, summing the three cameras
per metric. Skip the initial diagnostics history. Only complete groups
are shown; asynchronous results can lag frame sampling.

| Start | Groups | Opaque CPU µs | Opaque GPU µs |
| --- | ---: | ---: | ---: |
| Wet | 921 | 11.07 / 16.13 | 24.83 / 35.33 |
| Dry | 914 | 10.88 / 16.32 | 26.62 / 34.82 |

These diagnostics cover opaque passes only. Whole-frame GPU time was
unavailable. FIFO limits the observed cadence to about 120 Hz; repeat
runs before attributing small differences to a lighting change.

## Phase 2 — Ambient and directional lighting

Same machine, driver, release profile, seed, viewport and routes as Phase 0.
One `debug-tools` run per route with the clock running from noon at 1×,
600 seconds per day, elevation normals at strength 1, Environment reflections,
all panels closed. Median / p95, 930 FIFO frame intervals per route.

| Start | Frame ms | Complete groups | Opaque CPU µs | Opaque GPU µs |
| --- | ---: | ---: | ---: | ---: |
| Wet | 8.332 / 8.468 | 911 | 11.25 / 16.24 | 25.34 / 36.86 |
| Dry | 8.333 / 8.468 | 914 | 11.81 / 16.75 | 27.90 / 42.50 |

Opaque GPU medians were 0.51 and 1.28 µs above Phase 0. Single runs
cannot isolate that difference from variance. The GPU timings exclude
the shared 80-byte lighting upload. No new camera or compute pass.

With the Phase 0 frozen water settings, flat noon at (0, −300) matched
every baseline pixel. Default slopes changed RGB8 channels by at most
2/255 in both the wet and mixed scenes. Mean absolute differences in
8-bit units were 0.086 and 0.140 respectively. Both 53-pixel westward
crossings (wet at noon, mixed at 08:00) matched all 173,118 overlapping
pixels. After visiting X = −5000, returning to the mixed scene at 08:00
matched all 192,516 pixels.

Compared the mixed scene at 06:00, noon, 18:00 and midnight. Solar
altitude alone made dawn and dusk identical. The final ambient curve
adds cool morning and warm evening fill near the horizon. At midnight
the rocks, vegetation, sand and water remain distinguishable. Also
checked hardware reflections at 08:00 and midnight. Captures used
temporary instrumentation and are excluded from Git.

## Phase 3 — Procedural cloud shadows

The Phase 0 mixed scene was checked at noon with water and clouds frozen.
The 53-pixel move west across the chunk boundary matched all 173,118
overlapping pixels. Traveling to X = −5000 and returning matched all
192,516 pixels. With directional light disabled, switching cloud shadows
off changed zero pixels and the solar transmittance view was white.
The 07:00 and 17:00 projections differed at the same cloud displacement.
At fixed noon and camera position, resuming only the wind moved the shadow.

The noon comparison with and without clouds had a maximum difference
of 24/255 and a mean absolute difference of 4.69/255 across RGB channels.
The solar transmission view showed a soft band spanning land and water.

Same release `debug-tools` protocol and RTX 5060/Vulkan setup as Phase 2.
One paired run per route, toggling only cloud shadows. Frame interval and
summed opaque CPU/GPU timings are median / p95.

| Start | Clouds | Frames | Frame ms | Complete groups | Opaque CPU µs | Opaque GPU µs |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Wet | Off | 930 | 8.320 / 8.587 | 923 | 12.47 / 20.11 | 27.14 / 82.18 |
| Wet | On | 924 | 8.314 / 11.205 | 857 | 16.79 / 37.61 | 31.49 / 83.20 |
| Dry | Off | 930 | 8.313 / 8.750 | 900 | 12.34 / 21.80 | 28.67 / 78.85 |
| Dry | On | 930 | 8.322 / 8.604 | 922 | 11.88 / 18.13 | 33.02 / 92.67 |

Paired opaque GPU medians rose about 4.35 µs on both routes. An initial
clouds-on run reached 16.66 ms median FIFO interval on the wet route,
which did not repeat in the paired run. Treat frame cadence and tail
differences as inconclusive. No cached cloud texture or extra pass was
added; the shared lighting upload is now 128 bytes.

### Reflected-cloud follow-up

At the mixed scene with noon and water frozen, compare coverage 0 and 1
with solar and lunar cloud-shadow strengths both zero. Coverage changed
64,892 pixels in Environment mode and 62,867 in Hardware mode, with a
maximum channel difference of 6/255. A 53-pixel frozen westward crossing
matched all 173,118 overlapping pixels. This verifies that reflected
clouds are independent of the receiver's direct cloud attenuation.
Hardware geometry hits are unchanged by the reflected-cloud field.

## Phase 4 — Sprite lighting

Same Phase 0 hardware and routes, release `debug-tools`, default settings
and Environment reflections. One run per route, median / p95. These
measurements include the reflected-cloud follow-up and sprite lighting;
the earlier Phase 3 runs cannot isolate the cost of sprite shading.

| Start | Frames | Frame ms | Complete groups | Opaque CPU µs | Opaque GPU µs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wet | 930 | 8.329 / 8.546 | 920 | 12.12 / 18.58 | 38.40 / 99.58 |
| Dry | 922 | 8.322 / 11.599 | 839 | 16.52 / 46.22 | 40.96 / 107.78 |

The additional static atlas uses 256 bytes per 8 × 8 layer before GPU
padding. The shared dynamic lighting upload is 144 bytes. No additional
per-chunk texture, camera or render pass was introduced.

With water and clouds frozen in the mixed scene, compared flat sprite
normals with strength 0.35. At 08:00, 16:00 and 21:00, respectively,
6,742, 6,801 and 5,780 pixels changed. Maximum absolute RGB8 channel
differences were 20, 13 and 4. The normal and height views showed smooth
canopies, flat rock tops with beveled edges, and folded fern leaves.
The 08:00 westward 53-pixel crossing matched all 173,118 overlapping
pixels. After traveling to X = −5000 and returning, all 192,516 matched.
