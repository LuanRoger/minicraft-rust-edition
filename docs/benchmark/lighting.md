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

## Phase 5 — Dynamic object shadows

RTX 5060, same release `debug-tools` build setup and viewport as Phase 0.
Seed 42, frozen 08:00 sky, clouds and water. Environment water reflections
throughout. Follow the wet westward route at 480 px/s, sample 5.25–9.0 s
after startup. One run per mode; values are median / p95.

| Mode | Shadow map | Frame samples | Frame ms | Pass samples | Shadow CPU µs | Shadow GPU µs |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Off | — | 441 | 8.327 / 20.295 | — | — | — |
| Projected | 526 × 366 | 437 | 8.289 / 20.199 | 393 | 12.11 / 19.22 | 9.73 / 18.18 |
| Hardware full | 526 × 366 | 444 | 8.340 / 15.892 | 400 | 11.81 / 17.43 | 30.46 / 59.90 |
| Hardware half | 264 × 184 | 446 | 8.343 / 17.545 | 393 | 12.24 / 19.78 | 18.69 / 43.52 |
| Hardware quarter | 133 × 93 | 440 | 8.340 / 20.270 | 398 | 12.59 / 20.75 | 15.10 / 35.84 |

The `object_shadows` span includes rasterization or ray dispatch, not
BLAS/TLAS builds. Those retain separate `water_blas` / `water_tlas` spans
for the shared tracer. Frame p95 varied substantially even with shadows
off, so compare GPU pass times rather than inferring frame-rate differences.
The targets use four bytes per texel before GPU padding. No new per-chunk
texture; the dynamic lighting upload increases to 160 bytes.

In the frozen mixed scene at 08:00, projected and half-resolution ray
visibility both matched all 173,118 overlapping pixels across a westward
53-pixel move. The projected map matched all 192,516 pixels after eviction
and return. Early projected captures had 31 mismatched penumbra pixels;
reconstructing world coordinates from the exact texel center fixed them.
At the same location, full versus half differed at 1,805 visibility pixels;
half versus quarter differed at 4,026. Full has the sharpest edges, quarter
has visible four-pixel steps. Projected shadows visibly soften those edges
and cross the shore. The solar view changes direction in the afternoon;
the lunar view shows the separate nighttime channel.

With `WGPU_SETTINGS_PRIO=webgpu` suppressing ray queries on this adapter,
requested Hardware matched Projected pixel-for-pixel in both lit and
visibility views. The native Vulkan test traces an offscreen tree over
a completely dry patch and checks both the moving solar occlusion and
the inactive lunar channel.

## Phase 5.5 — Shadow refinement

Ryzen 7 5700X, RTX 5060, Vulkan 620.85.02, Bevy 0.20.1, wgpu/Naga
30.0.2. Release `debug-tools`, panels closed, FIFO, 1050 × 730 window,
526 × 366 logical pixels, Environment reflections, seed 42, 25 resident
chunks throughout the sampling windows. Freeze clouds, atlas and water,
set 08:00. For each site, move east one pixel per frame for 230 frames,
starting 115 px west of the center. Discard the first 70 frames per
site. In order: sparse (−4608, 7680), forest (−4608, 5632), connected
rock (7680, 7680), water (7680, 6656). The central 32 × 22 tiles have
17 trees at the sparse site, 49 in the forest, 174 rock tiles at the
rock site and 620 wet tiles at the water site.

One run per mode, 640 real frame deltas each. Median / p95. Deduplicate
diagnostics by timestamp; asynchronous delivery may shift site attribution
by a few frames. No screenshot readback during measurements.

| Mode | Frame ms | Pass samples | Shadow CPU µs | Shadow GPU µs | GPU medians by site, µs |
| --- | ---: | ---: | ---: | ---: | --- |
| Off | 8.335 / 8.411 | — | — | — | — |
| Legacy capsule | 8.333 / 8.431 | 635 | 12.30 / 17.50 | 8.19 / 13.31 | 6.40, 7.94, 11.01, 9.22 |
| Sprite, contact strength zero | 8.334 / 8.438 | 624 | 12.48 / 17.41 | 8.45 / 14.85 | 6.14, 8.45, 11.78, 8.45 |
| **Sprite with contact** | **8.337 / 8.428** | 636 | 12.11 / 16.86 | **8.45 / 13.06** | 6.14, 8.45, 12.03, 7.42 |
| Opaque boxes | 8.331 / 10.065 | 618 | 13.43 / 33.17 | 27.65 / 35.33 | 23.55, 27.90, 29.95, 26.88 |
| Alpha billboards | 8.336 / 8.438 | 635 | 16.72 / 23.70 | 33.79 / 42.50 | 28.93, 33.79, 40.70, 34.05 |
| Volumes | 8.333 / 8.442 | 632 | 16.37 / 22.68 | 31.74 / 40.45 | 27.14, 31.23, 35.84, 33.28 |

FIFO limits interpretation of frame time. Box frame p95 rose in the
forest; one run cannot isolate a cause. Contact shares the projected
draw and footprint calculation. Zero strength still executes that shader;
an isolated contact duration is unavailable. A cached R8 image at logical
resolution would cost 1 MiB per chunk (25 MiB resident before margins),
need neighbor borders and invalidation on pivot/radius edits. Keep the
instanced calculation. No chunk cache was built or timed.

All enabled modes use a 770,064-byte RGBA8 target, 1,792 bytes of masks
and a 320-byte uniform. Raster instances cost 16 bytes each (1,986–2,138
at the four sites). Hardware uses 192,516 rays at this hour. The shared
tracer builds 9 BLAS covering 2,188 unique triangles, including comparison
geometry. One-time `water_blas` CPU/GPU times were 1.60/0.78 ms for
boxes, 1.60/0.77 ms for billboards and 1.63/0.78 ms for volumes, including
initial tracer setup. `water_tlas` measurements include streaming:

| Mode | Settled TLAS instances | Updates | CPU µs median / p95 | GPU µs median / p95 |
| --- | ---: | ---: | ---: | ---: |
| Boxes | 5,299–5,481 | 14 | 450 / 912 | 120 / 191 |
| Billboards | 5,223–5,354 | 14 | 551 / 800 | 126 / 228 |
| Volumes | 4,313–4,463 | 14 | 637 / 949 | 119 / 199 |

Counts include reflection instances. Sizes exclude padding, driver
allocations and acceleration structure storage, which was unavailable.
The Vulkan test confirmed candidate barycentrics, mask texture loads,
transparent rejection and explicit acceptance on the same vertical quad.

### Visual checks and choice

At (−1024, −300), inspect 05:30, 06:30, 09:00, 12:00, 15:00,
17:30, 18:30 and 00:00. Capture 241 consecutive frames at six simulated
minutes per frame. The two midnight images matched in grayscale. The
largest frame-to-frame mean absolute grayscale change was 3.88/255
near sunset. Morning and afternoon shadows reversed direction while
the contact remained at the trunk. Long detached capsules disappeared;
the largest default tree's projection asymptotes to 32 px. The cliff
shadow follows exposed edges. Also inspect the cactus shoreline at
(−6656, −6656), forest, rock site and hardware water with volumes.

Across a 53 px westward chunk crossing, all 173,118 overlapping grayscale
pixels matched for sprite solar visibility, contact and volume solar
visibility. All 192,516 sprite visibility pixels matched after eviction
at X = −5000 and return, and after switching seed 42 → 43 → 42.
Forcing `WGPU_SETTINGS_PRIO=webgpu` produced identical solar visibility
to sprites for each hardware request.

Boxes retain conspicuous rectangles. Crossed alpha planes preserve
cutouts but narrow overhead and can form two lobes at oblique angles.
Volumes keep overhead cover but infer depth, round off fine features
and cost more than projection. Ray range fade can thin the distant
edge of a crown. The projected mask gives readable silhouettes, a
stable base and the lowest measured cost among the refined paths.

An offline filter comparison used signed distance to the nearest
opposite mask texel minus half a texel, interpolated along the stretched
axis with gradient-based scale correction. At 16 × 24, the distance
filter produced 75/92/75 partially covered pixels for oak/fern/cactus;
five nearest alpha taps produced 59/76/60. At 16 × 6 the counts were
30/43/31 versus 27/34/23. Keep alpha taps for sharper edges. This was
a coverage experiment, not a GPU timing comparison.

## Phase 6 — Celestial water

Release `debug-tools`, RTX 5060 Vulkan, seed 42, 1050 × 730 window,
526 × 366 logical pixels. Freeze the clouds, waves and atlas animation at
their starting phases. At (−1024, −300), inspect 00:00, 05:30, 06:30,
08:00, 12:00, 15:00, 17:30 and 18:30 in Environment and Hardware. Both
show a cool night, warm twilight, and brighter water and shore at noon.
The shallow-to-deep gradient and foam remain visible. Hardware adds
shoreline and vegetation reflections over the same sky used for misses.

- At noon, all 173,118 overlapping RGB pixels matched across a frozen
  53 px westward chunk crossing in each mode.
- Requests for Hardware with `WGPU_SETTINGS_PRIO=webgpu` matched
  Environment pixel-for-pixel at midnight, 08:00, noon and twilight.
- For an isolated glint check, turn waves off, set view elevation to
  65° and azimuth to 90°, and use full cloud coverage. With solar cloud
  strength zero, toggling noon highlights changed 64,969 pixels by up to
  33 RGB levels. With solar cloud strength one, toggling highlights
  changed zero pixels. At midnight with lunar cloud strength zero, the
  same toggle changed 64,969 pixels by up to 11 levels. Disabling
  object shadows at noon changed 4,530 pixels near casters.
- The hardware reflection preview had 2,023 hit pixels at noon. Increasing
  solar cloud strength changed 148 of those hits and left the reflected
  sky on miss pixels independent of receiver transmittance.

The light upload grows from 160 to 192 bytes. The 264 × 184 hardware
reflection target grows from 194,304 to 388,608 bytes before padding to
store hit distance at half-float precision. Trace resolution and ray count
are unchanged. This pass was validated visually and functionally; no new
timing comparison was recorded.

## Phase 7 — Local lights and bloom

Same seed 42, RTX 5060, Ryzen 7 5700X, Vulkan 620.85.02, release
`debug-tools` with panels closed, 1050 × 730 window, 526 × 366 logical
target and FIFO. Freeze procedural water, atlas, sky and clouds. Use
Environment reflections, unshadowed local lights, default emitter
positions and strengths. Camera (0, −65) faces the inlet; (0, 105) is
mostly dry. Discard 60 frames and sample 120 per case, one run each.
Frame milliseconds are median / p95.

| Configuration | Inlet | Mostly dry |
| --- | ---: | ---: |
| Noon, three sources | 8.331 / 8.476 | 8.328 / 8.523 |
| Midnight, demo off | 8.333 / 8.478 | 8.330 / 8.466 |
| Midnight, three sources | 8.340 / 8.473 | 8.333 / 8.514 |
| Midnight, three sources and bloom | 8.339 / 8.488 | 8.329 / 8.521 |

Bevy's `render/bloom/elapsed_gpu` median / p95 was 77.31 / 78.08 µs
at the inlet and 77.06 / 78.08 µs over dry land (115 unique timestamps
each). FIFO masks small frame differences. Local diffuse evaluation
shares existing material draws, so these measurements do not isolate
its GPU cost. The shared light map is now 101 RGBA32F texels (1,616 B).
HDR intermediates use eight bytes per pixel before padding. Bloom adds
its own mip chain. No new per-chunk textures or light entities per tile.

At (0, 0), inspect frozen noon and midnight. The colors stand out most at
night. Toggling illumination and emission off reproduced the demo-off
image exactly. With bloom off, enabling cylinder occlusion changed
4,284 pixels and cast a wedge behind the tree north of the cyan light.
Emission changed 681 pixels in the hardware reflection preview, including
colored streaks on the inlet. A 53 px westward move matched all 173,118
overlapping RGB pixels without bloom. Native bloom downsamples in screen
space: 1,183 pixels varied by at most 2/255 with bloom enabled. Disable
bloom for exact world-pixel comparisons.

## Phase 8 — Planar Radiance Cascades

Same machine, driver, window, logical target and release profile as Phase 7.
Seed 42, origin, midnight, frozen sky/clouds/water, Environment, three
default lights, bloom off. One FIFO run, 30 warm-up frames then 60 frame
samples per setting. GPU columns give median / p95 microseconds for
57–60 distinct Bevy timestamps per pass. Frame times are median / p95 ms.

| Mode (pixels per cell, base directions, range in cells) | Emitted | Bounce | Frame |
| --- | ---: | ---: | ---: |
| Direct | — | — | 8.335 / 8.561 |
| Emitted (4, 8, 32) | 302 / 314 | — | 8.336 / 8.465 |
| Bounce (4, 8, 32) | 300 / 317 | 300 / 305 | 8.337 / 8.607 |
| Bounce (1, 8, 32) | 1824 / 2269 | 1705 / 1988 | 8.330 / 8.674 |
| Bounce (4, 4, 32) | 189 / 200 | 191 / 200 | 8.324 / 8.523 |
| Bounce (4, 8, 16) | 148 / 150 | 148 / 161 | 8.336 / 8.485 |

FIFO limits frame comparisons. Changing cell size also changes physical
reach. Storage estimate: two RGBA32F interval buffers, two RGBA32F
material/source buffers and RGBA16F output cost `32D + 40` bytes per
cell. At D=8 this is 20.8 MiB (288 × 256) or 102.5 MiB (688 × 528),
excluding uniforms, driver overhead and CPU
scene data. Shortening range also shrinks padding.

`cargo test --locked compare_cascades_to_reference -- --ignored --nocapture`
reads back the finest Vulkan intervals and compares 1,436 open receivers
against 256 full-range CPU rays per receiver at R=32. Maximum of the
three channel mean absolute errors:

| D | Emitted | Bounce | Transmittance MAE |
| --- | ---: | ---: | ---: |
| 4 | 0.01022 | 0.00122 | 0.00992 |
| 8 | 0.00787 | 0.00034 | 0.00838 |

At D=8 the red channel measured 1.001 at (48,61) and zero behind the
wall at (61,55). The green reflector produced a visible green patch.
The slit softens and the range cutoff shows steps; coarse interpolation
can leak across thin edges. No obvious ringing in the reference capture.
In the world, one bounce changed 44,694 pixels by at most 7/255. Moving
53 pixels west matched all 173,118 overlapping pixels. Returning to
direct mode reproduced the original frame exactly.
