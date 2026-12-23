# Particles Phase 0 — renderer inspection (incomplete)

This is an inspection record, not a compatibility decision or a current
performance baseline. The compute-to-draw spike, enabled-device capability
probe, and release measurements remain outstanding.

## Dependencies and device

`Cargo.lock` pins Bevy 0.20.1 and wgpu 30.0.2. `Cargo.toml` enables the
Bevy sprite renderer, core pipeline and post-processing; it does not add
Hanabi. On the inspection machine, `vulkaninfo --summary` reports a GeForce
RTX 5060 with NVIDIA 620.85.02 and Vulkan 1.4.357. This identifies an
available adapter, not necessarily the adapter or backend selected by a
particular run of the game.

The older [lighting measurements](lighting.md#device-check-and-timings)
record enabled timestamp and experimental ray-query features and several
adapter texture-format capabilities on this hardware. Those are historical:
query the actual `RenderDevice` and `RenderAdapter` again during the spike.
In particular, enabled compute limits, storage-buffer binding sizes,
vertex-stage storage, indirect draw support, workgroup dimensions, relevant
texture usages and enabled timestamp features have not been verified here.
Do not infer them from Vulkan adapter support.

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
  target exists before water composition; the presented world target
  contains the resulting terrain and water after world rendering.
- `Stream` owns loaded chunk data and bounds pending work to four tasks,
  with radius two. Its eviction and ready-result handling are the current
  lifecycle seams; no separate particle chunk manager is needed.
  `Clouds` contains wind angle and speed for cloud displacement. Ground
  wind can derive from these, but should not assume identical velocity.

## Next validation

Run a small compute-to-quad experiment on the game's existing render device,
including pipeline readiness, explicit ordering and logical-pixel alignment.
Report an effective bounded fallback if compute or indirect drawing is not
available. Then measure current release builds at fixed settings in both the
forest and water sites documented in
[lighting Phase 5.5](lighting.md#phase-55--shadow-refinement), recording
frame median/p95 and available GPU pass timings. Historical measurements
there used different revisions and are not a substitute for this baseline.
