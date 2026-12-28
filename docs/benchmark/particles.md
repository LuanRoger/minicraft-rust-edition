# Particles Phase 0 — renderer compatibility and baseline

Earlier captures are historical. The compatibility spike, shared wind field,
and firefly terrain lights were removed. Draw strategy now lives in the F8
panel. The benchmark scenes and startup flags have since been removed; all
commands below using them require the original revision.
Particles now run by default; use F8 to disable them interactively.

## Dependencies and device

`Cargo.lock` pins Bevy 0.20.1 and wgpu 30.0.2. `Cargo.toml` enables the
Bevy sprite renderer, core pipeline and post-processing. The spike adds no
dependencies. It prints the selected adapter/backend, enabled device
features and limits, and adapter downlevel capabilities and format usages.

The game selected Vulkan on an NVIDIA GeForce RTX 5060, driver 620.85.02.
The adapter reported `COMPUTE_SHADERS`, `VERTEX_STORAGE` and
`INDIRECT_EXECUTION`. The enabled device exposed a 2,147,483,644-byte
storage binding limit, a 4,294,967,295-byte buffer limit, and 524,288
storage bindings per shader stage. Compute allowed 1,024 invocations per
group, dimensions up to 1,024 × 1,024 × 64 (subject to the invocation
limit), 49,152 bytes of workgroup storage, and 65,535 workgroups per
dispatch dimension. `TIMESTAMP_QUERY`, `TIMESTAMP_QUERY_INSIDE_ENCODERS`,
`TIMESTAMP_QUERY_INSIDE_PASSES`, `INDIRECT_FIRST_INSTANCE` and
`EXPERIMENTAL_RAY_QUERY` were enabled; the spike does not require a
nonzero first instance or ray queries.

Adapter format checks reported `Bgra8UnormSrgb` as sampleable/filterable and
renderable, with no storage usage. `Rgba16Float`, `Rgba8Unorm` and
`Rgba32Float` reported filtering, render attachment and storage support;
`Rgba16Uint` reported storage and render attachment support without
filtering. These are adapter reports. Only the existing scene textures and
the spike's `Rgba16Float` color attachment were exercised for this phase.

## Render resources and ordering

- `src/rendering/presentation.rs` creates a nearest-sampled
  `Bgra8UnormSrgb` world target for the order -1 `TerrainCamera`, which uses
  HDR and linear tonemapping. Its initial size is 480 × 270; resizing
  computes even logical dimensions from the physical window and integer
  presentation scale. The order 0 screen camera presents it on layer 1.
  `src/main.rs` rounds the world camera position to logical pixels.
- The order -2 floor camera uses layer 2 and an independently rendered,
  transparent `Bgra8UnormSrgb` target with four guard pixels per edge.
  Water samples this target during world rendering. Airborne particles
  should not accidentally become part of this refraction source.
- `src/rendering/atlas.rs` shares a mesh, 8 × 8 texture-array layers and
  per-chunk packed tile data. Vegetation is part of chunk rendering, not
  individual sprite entities. Wet chunks also bind a water field containing
  wetness and depth; procedural elevation remains in CPU chunk data and
  is not directly physical surface height.
- `TerrainMaterial` and `WaterMaterial` bind the shared `Rgba32Float`
  light-data texture and optional shadow and GI textures; water also binds
  its reflection texture, floor target, tile data and atlas. Cloud
  parameters are packed into the light-data texture, rather than exposed
  as a separate transmittance texture.
- Reflection and GI prepare data on the main world and submit compute on
  the render world in `RenderSystems::PrepareBindGroups`. GI uses
  `DiagnosticsRecorder` spans. Reflection code also owns the existing
  wet bitset, object proxies and optional ray-query resources. The floor
  target and surface/lighting inputs are available before water composition.
  After the world main pass, the HDR attachment holds the composed terrain
  and water, including lighting already applied by their materials. It
  is a draw destination, not a source of particle irradiance.
- `Stream` owns loaded chunk data and bounds pending work to four tasks,
  with radius two. Its eviction and ready-result handling are the current
  lifecycle seams; no separate particle chunk manager is needed.
  `Clouds` contains wind angle and speed for cloud displacement. Ground
  wind can derive from these, but should not assume identical velocity.

## Compute-to-draw spike

```sh
cargo run --release --locked -- --particle-spike
cargo run --release --locked --features debug-tools -- --particle-spike
```

Look for four magenta quads near the world origin. Pipelines and buffers
are created in `RenderStartup`; the render systems skip until the spike
and view bindings are ready. `PrepareBindGroups` submits one compute
dispatch for the frame on Bevy's queue. It writes four world-space
positions and, in indirect mode, a 16-byte non-indexed draw record.
The terrain view consumes both in a later pass, after `Core2d`'s main
pass and before post-processing. The pass reuses the view uniform and
current HDR attachment. The standalone WGSL reads `clip_from_world` at
offset zero in Bevy 0.20.1's `ViewUniform`. Unrotated quads have integer
world-space edges, so the rounded camera and even logical target align them
to whole pixels. The refraction floor and final presentation
cameras do not draw the quads. No CPU readback is used.

Both game builds selected **compute + indirect** on NVIDIA. Screenshots
at 1× integer presentation contained exactly four solid 4 × 4 pixel components with
24-pixel horizontal spacing and 16-pixel vertical separation between rows,
matching the WGSL coordinates. The positions and indirect arguments are
only written by the compute dispatch in this mode. The in-motion
chunk-crossing alignment regression remains unverified.

**Decision:** continue with a small custom implementation on Bevy's device.
Use storage-fed instancing and indirect drawing where supported. The spike
uses a fixed four-instance direct draw if indirect is unavailable, or four
vertex-generated markers if compute/storage is unavailable. It logs the
effective mode. Lower-capability adapters were not available to exercise
the fallbacks.

## Release baseline

```sh
cargo build --release --locked --features debug-tools
for run in 1 2 3; do
    for scene in forest water; do
        target/release/minicraft-rust-edition --particle-baseline "$scene"
    done
done
```

Use the same physical window size and display refresh for comparisons.
Leave F3 closed. The sampler holds the camera at the selected site, waits for all
25 chunks, warms up for five seconds, then records 30 seconds of real
frame intervals and Bevy GPU timestamp diagnostics. If the logical size
changes or chunks are unloaded during sampling, it restarts the sample.
Each reported pass sums same-named scopes across views for a sampled frame;
asynchronous diagnostics can yield fewer samples than frame intervals.

Settings: `84b30e0` plus the Phase 0 changes, release profile on Linux
(Omarchy, Wayland), AMD Ryzen 7 5700X,
15.5 GiB RAM, GPU and driver above. Seed 42, stationary camera at
`(-4723, 5632)` for dense forest and `(7565, 6656)` for open water; chunk
radius 2. Noon and cloud displacement paused, procedural water at phase
zero (atlas animation still on). Default composite water with waves,
refraction and caustics; environment reflections, object shadows on,
GI off. Particle spike off. The compositor used a 119.98 Hz output, scale
1, without variable refresh. The physical window was 941 × 1030 and the
logical target was 942 × 1030 at 1× integer presentation. Frame intervals
include presentation pacing and are not a GPU throughput measurement.
The two stationary routes measure steady-state rendering; use a separate
moving-camera run to measure streaming and reallocation costs.

| Scene | Run 1 median / p95 (ms) | Run 2 median / p95 (ms) | Run 3 median / p95 (ms) |
| --- | ---: | ---: | ---: |
| Dense forest | 8.3315 / 8.4531 | 8.3315 / 8.4487 | 8.3311 / 8.4460 |
| Open water | 8.3333 / 8.4596 | 8.3318 / 8.4511 | 8.3320 / 8.4491 |

Each run captured 3,601 frame intervals. The table below gives the median
of the three run medians and the median of the three run p95 values.

| GPU pass | Forest median / p95 (µs) | Water median / p95 (µs) |
| --- | ---: | ---: |
| Auxiliary views | 2.30 / 2.56 | 2.30 / 2.56 |
| Bloom | 86.78 / 87.55 | 85.76 / 87.04 |
| Main opaque 2D | 143.87 / 146.18 | 209.66 / 213.50 |
| Main transparent 2D | 19.20 / 19.71 | 19.20 / 19.71 |
| Object shadows | 24.06 / 29.70 | 18.69 / 24.06 |
| Tonemapping | 19.71 / 19.97 | 19.71 / 19.97 |
| Upscaling | 37.38 / 38.14 | 37.38 / 38.14 |

Water is part of the main-pass timings. GI and hardware reflection passes
were inactive with these settings, so they have no samples.

## Phase 2 renderer comparison

```sh
cargo build --release --locked --features debug-tools
for run in 1 2 3; do
    target/release/minicraft-rust-edition --particles --particle-direct --particle-baseline origin
    target/release/minicraft-rust-edition --particles --particle-baseline origin
done
```

Same RTX 5060/Vulkan setup, seed and fixed lighting/water settings as above.
The camera is stationary at the origin so both demo emitters are visible.
Each mode uses the same 65,536-slot pool, sprite atlas and blend batches.
The sampler waits for chunk loading, warms up for five seconds and collects
30 seconds per run with F3 closed.

The fixed draw submits 393,216 procedural vertices per view. The demo's
36 spawns per second and 3.5 s maximum lifetime bound the live pool to
fewer than 130 particles at once, so over 99.8% of the fixed vertex slots
go to inactive particles. This is a workload bound derived from the
submitted draw sizes and demo rates, not a GPU invocation counter. The
timings below measure the tradeoff between skipping that vertex work and
reading the full pool in compute. The render list, three argument records
and counters use 393,288 additional buffer bytes at default capacity.

| Scope | Fixed direct median / p95 | Compacted indirect median / p95 |
| --- | ---: | ---: |
| Whole frame (ms) | 8.3301 / 8.4722 | 8.3320 / 8.4670 |
| Simulation dispatch (µs) | 15.87 / 19.71 | 16.13 / 19.97 |
| Compaction (µs) | — | 8.96 / 9.73 |
| Finalize arguments (µs) | — | 6.14 / 6.14 |
| Draw (µs) | 31.49 / 31.49 | 2.82 / 3.07 |

Each cell reports the median of three run medians and of three run p95s.
Summing the render-scope medians gives about **17.92 µs indirect vs
31.49 µs direct** (43% lower). This excludes the counter clear, any gaps
between GPU passes, and CPU submission. Frame intervals remained close to
the 120 Hz presentation period. This is a sparse demo workload, not a
dense-particle or cross-adapter result.

## Phase 3 wind comparison

```sh
cargo build --release --locked --features debug-tools
for run in 1 2 3; do
    target/release/minicraft-rust-edition --particles --particle-baseline origin
    target/release/minicraft-rust-edition --particles --particle-baseline origin --particle-wind-field
done
```

Same RTX 5060/Vulkan release setup, camera, seed, 65,536-slot pool, and
30-second sample protocol as Phase 2. Both routes use compacted indirect
drawing and default wind settings. The cloud clock is frozen by the
sampler; particle wind advances normally on the separate simulation
clock. The texture path stores RG vectors in three 64 × 64
`Rgba16Float` layers (96 KiB), with spatial filtering and 20 Hz time
samples. Format support and actual texture writes/sampling were exercised
on this device. The renderer logs the effective path at startup.

| Scope | Direct median / p95 | Texture median / p95 |
| --- | ---: | ---: |
| Whole frame (ms) | 16.659 / 17.033 | 16.656 / 17.102 |
| Simulation dispatch (µs) | 9.73 / 18.94 | 10.24 / 22.78 |
| Wind texture generation (µs) | — | 7.17 / 12.29 |

Each cell summarizes three runs as in Phase 2. Texture generation ran
about 20 times/s; simulation ran at 60 ticks/s, with some ticks grouped
into one dispatch. Reported GPU diagnostics are asynchronous and can omit
samples. Observed frame pacing varied between roughly 60 and 120 Hz, so
these frame intervals are not evidence of a throughput difference.
**Keep direct evaluation as the default:** sampling did not reduce the
simulation dispatch median, and it added a separate generation pass.
These results cover the sparse demo; repeat with dense emitters before
choosing a wind path for a high-occupancy pool.

## Phase 6 lighting comparison

```sh
cargo build --release --locked --features debug-tools
for budget in 0 8 32; do
    target/release/minicraft-rust-edition --particles \
        --particle-baseline shore-night --particle-lights="$budget"
done
```

One 30-second release capture per budget on RTX 5060/Vulkan, seed 42,
midnight, `(-4723, 5632)`, the same 942 × 1030 logical target and 65,536
slots as before. The count is an upper bound; this scene does not
consistently provide 8 or 32 visible fireflies. GI is off, water uses
environment reflections, and existing bloom is enabled.

| Scope (µs, median / p95) | 0 | 8 | 32 |
| --- | ---: | ---: | ---: |
| Light selection | — | 345.09 / 345.60 | 105.98 / 131.33 |
| Main opaque 2D | 149.25 / 153.60 | 169.22 / 171.78 | 215.55 / 217.86 |
| Particle draw | 8.96 / 9.73 | 9.22 / 9.73 | 8.96 / 9.73 |

Selection scans disjoint stripes of the additive pool. Smaller budgets
give each active lane a longer serial scan; larger budgets cost more
terrain sampling. Frame pacing varied between 60 and 120 Hz, so compare
GPU scopes rather than frame intervals. Keep emission-only as the
default; both injection budgets add measurable work for this scene.

## Phase 8 impact and ripple comparison

```sh
cargo build --release --locked --features debug-tools
target/release/minicraft-rust-edition --particles --particle-rain=1 --particle-baseline water
```

One 30-second capture per revision on RTX 5060/Vulkan after the same
five-second warmup, seed 42, 25 loaded chunks, 65,536 particle slots,
942 × 1030 logical target and environment reflections. Phase 7 retired
rain at height zero; Phase 8 uses part of the same pool for splashes.

| GPU scope (µs, median / p95) | Phase 7 | Phase 8 |
| --- | ---: | ---: |
| Simulation (includes surface queries) | 12.54 / 13.06 | 15.36 / 16.38 |
| Impact consumer | — | 7.17 / 7.42 |
| Ripple resolve | — | 8.45 / 8.96 |
| Main opaque 2D (includes water optics) | 214.78 / 218.11 | 229.89 / 233.73 |

The opaque scope does not isolate reflection from refraction, lighting or
other water shader work. Hardware ray-query cost was not measured. These
single captures give scope timings, not run-to-run uncertainty or an
isolated per-impact cost.

## Phase 9 diagnostics-off check

Repeated the Phase 8 full-rain `water` scene three times in release with
`debug-tools` and no particle panel. Same RTX 5060/Vulkan, seed, capacity,
942 × 1030 logical target and environment reflections. The table shows
the range of run medians and p95s in µs, with one pre-Phase-9 reference:

| GPU scope | Before median / p95 | Phase 9 median range / p95 range |
| --- | ---: | ---: |
| Simulation | 15.10 / 19.20 | 14.34–15.10 / 16.13–18.94 |
| Compaction | 10.50 / 12.03 | 8.70–11.52 / 11.26–13.06 |
| Particle draw | 13.31 / 13.82 | 13.82–14.08 / 14.34–14.85 |
| Impact consumption | 7.42 / 8.19 | 7.17–7.42 / 7.68–8.19 |
| Ripple resolve | 8.19 / 8.70 | 8.19–8.45 / 8.70–8.96 |

Phase 9 median CPU span times were 1.94–2.16 µs for simulation encoding
and 1.32–1.62 µs for drawing. These spans do not include total CPU
submission or prepare cost. Frame pacing varied between 60 and 120 Hz.
This is a regression check, not a saturated-capacity sweep or a measurement
of the debug readback overhead. The captures did not read back occupancy or
loss counts; the interactive panel reports those separately.
