# Minicraft Rust Edition — Water Implementation Plan

**Status:** Stage 2 complete; shoreline foam and coastal waves are next\
**Scope:** Water rendering and reflection experiments\
**Prerequisite:** A working, streamable terrain with continuous elevation data and pixel-perfect rendering.

## 1. Objective

Implement a visually rich water surface for the 2D top-down technical demo, combining retro pixel art with modern GPU rendering techniques. Water must be integrated into the existing procedural world, remain continuous across chunk boundaries, and provide a measurable experiment with hardware ray tracing.

The result should look convincing in motion without requiring a full fluid simulator, a player character, or a migration of the game to 3D. Preserve the existing terrain renderer and the independent world-generation architecture.

### Scope

- Depth-dependent color, transparency and visible underwater terrain.
- Animated surface waves and ripples.
- Shoreline transitions, foam and coastal waves.
- Screen-space refraction and optional stylized caustics.
- Surface normals and directional specular highlights.
- Genuine hardware ray-traced reflections using an auxiliary representation of the world, subject to technical feasibility.
- Pixel-perfect presentation, runtime quality controls and diagnostics.

Rain, swimming, collision changes, player-generated splashes, fluid flow, dynamic water levels, and the complete lighting system are outside this milestone. The later particle and character milestones can build on its outputs.

## 2. Architecture

Keep authoritative world data on the CPU. Rendering consumes derived water data and does not change terrain classification. Use existing chunk lifecycle events or systems rather than introducing a second chunk manager.

```mermaid
flowchart TD
    A[Procedural world and elevation] --> B[Water data per chunk]
    B --> C[Mask, depth, shoreline distance]
    C --> D[GPU textures and water geometry]
    A --> E[Auxiliary reflection scene]
    E --> F[Ray-query reflection pass]
    G[Dry scene and underwater floor] --> H[Water surface shader]
    D --> H
    F --> H
    H --> I[Pixel-perfect world composition]
    I --> J[Integer-scale presentation]
    K[Debug controls] --> H
    K --> F
```

Suggested organization, adapted to the actual repository:

```text
src/
  rendering/
    water/
      mod.rs
      data.rs
      material.rs
      shoreline.rs
      reflections.rs
      diagnostics.rs
assets/
  shaders/
    water.wgsl
    water_reflections.wgsl
docs/
  experiments/
    water.md
```

Create modules as needed instead of introducing empty abstractions. Use a dedicated `WaterPlugin` if it fits the existing plugin structure. Keep Bevy version-specific render APIs within the rendering layer. Use the project's existing WGSL/WESL conventions and pinned dependency versions.

### Water data contract

| Field | Source | Purpose |
| --- | --- | --- |
| Water mask | Terrain classification | Restrict rendering and effects to wet cells |
| Continuous depth | Elevation relative to water level | Tint, light attenuation and underwater visibility |
| Shoreline distance | Distance to the land-water boundary | Foam, coastal waves and shoreline falloff |
| World-space origin | Chunk coordinates | Stable wave phase and noise sampling |
| Optional floor color | Underwater floor material or existing terrain data | Visible substrate through shallow water |

For the current example thresholds in AGENTS.md, a sea level of 0.40 would cover shallow and deep water. Keep this synchronized with the actual generation configuration. Define normalized depth as `clamp((water_level - elevation) / depth_range, 0, 1)` for cells classified as water. This is an artistic depth proxy, not a measurement in meters.

The initial chunk configuration is 64 × 64 tiles, with a nominal tile size of 16 × 16 pixels. Read existing configuration rather than hardcoding these values again. Use a texture or packed data representation per chunk; avoid an ECS entity per water tile.

## 3. Implementation stages

### Stage 0 — Baseline and compatibility

- [x] Inspect the existing terrain data, chunk renderer, camera, Bevy version and resolved wgpu version.
- [x] Confirm how water tiles, elevation, atlas sampling and chunk boundaries are currently represented.
- [x] Record a fixed world seed, camera path and baseline release-build performance.
- [x] Verify native GPU adapter/backend selection and experimental ray-query support against the actual dependency versions. Run the compatibility spike described in Stage 5 early, in isolation, to discover blockers before designing the final reflection pass.
- [x] Preserve the current terrain renderer as a comparison baseline.

Deliverable: baseline screenshots and timing data, plus a documented rendering and ray-tracing compatibility decision.

See the [Stage 0 results](experiments/water-baseline.md).

### Stage 1 — Water geometry and depth-based shading

- [x] Derive the water mask and depth from each generated chunk.
- [x] Upload the derived fields with an appropriate texture format (e.g. packed normalized channels, or float depth if precision requires it). Sample categorical masks with nearest filtering.
- [x] Render a water layer using a chunk mesh and a custom 2D material, or an equivalent supported extension of the existing renderer.
- [x] Exclude dry tiles using the water mask or geometry. Avoid drawing the original opaque water sprite twice.
- [x] Add shallow, intermediate and deep colors, with optional depth-dependent absorption of the floor color.
- [x] Provide a simple original or authorized underwater substrate where the generator does not yet supply one. Do not imply that transparent water can reveal nonexistent terrain.
- [x] Keep textures and meshes synchronized with chunk creation, regeneration and unload.

See [depth shading](terrain.md#water-depth) and [Stage 1 measurements](benchmark/water.md#water-depth-shading).

Visual direction: shallow water is lighter and reveals more of the floor; deeper water is darker and more opaque. Use a limited palette or quantized color ramp rather than a continuous photographic gradient.

Acceptance: water classification matches terrain, there are no dry-cell spills or chunk gaps, and depth remains continuous across chunks.

### Stage 2 — Animated surface and pixel-perfect motion

- [x] Sample two or three world-space directional waves with different frequencies and speeds.
- [x] Derive a normal from the wave gradient. Use a common surface normal for highlights, refraction and later reflection directions.
- [x] Animate in the shader using a shared time value rather than updating entities or textures every frame.
- [x] Expose wave amplitude, speed, frequency and direction.
- [x] Quantize effect sampling to the logical world-pixel grid; optionally quantize time for a stepped retro animation.
- [x] Add restrained directional specular highlights using a configurable light direction, intensity and roughness proxy.

See [water motion](terrain.md#water-motion) and [Stage 2 measurements](benchmark/water.md#water-motion).

A simple starting model is a sum of sine waves evaluated in world coordinates. Do not implement FFT oceans, fluid solvers or geometric wave displacement in the first pass.

Acceptance: waves move consistently across the entire surface, without phase resets at chunk boundaries or shimmering caused by camera motion. Moving the camera must not change the phase at a fixed world position.

### Stage 3 — Shoreline, foam and coastal waves

- [x] Compute unsigned Euclidean distance to dry tile squares, capped at four tiles.
- [x] Sample a deterministic five-tile halo including the interpolation margin.
- [x] Run the bounded CPU distance transform on chunk workers.
- [x] Upload distance in normalized tile units alongside depth.
- [x] Generate wet-side foam with world-space noise and animated pulses.
- [x] Propagate coastal waves toward shore using the same distance field.
- [x] Keep surface amplitude consistent in shallows; fade coastal waves by distance to shore.

See [shoreline design](terrain.md#shoreline) and [Stage 3 measurements](benchmark/water.md#water-shoreline).

Distance calculation and water depth are separate concepts: a deep lake can have steep banks, and a shallow area can be far from shore. Do not substitute one field for the other.

If tile-resolution distance looks blocky, test a higher-resolution field, a smooth coastline mask, or sub-tile interpolation that respects the underlying terrain. Keep foam clipped to water. Recompute affected chunks when the mask changes; no per-frame distance transform is necessary for static shorelines.

Acceptance: foam follows coastlines, including diagonal and concave boundaries, remains stable while streaming chunks, and never forms artificial lines at chunk edges.

### Phase 3.5 — Water visual refinement

See [depth and motion](terrain.md#water-depth), [visual comparisons and timings](benchmark/water.md#water-visual-refinement).

#### Depth shading

- [x] **Remove discrete depth color bands.** Use the continuous depth value
  when calculating the water color. Keep pixel-grid sampling for spatial
  consistency, but do not quantize depth into a fixed number of color bands.

- [x] **Implement continuous depth-based light absorption.** Experiment with
  exponential attenuation using the water depth and configurable RGB
  absorption coefficients. Blend the visible underwater floor toward a
  water color as depth increases. Perform color calculations in linear space.

- [x] **Reduce shallow-to-deep color contrast.** Tune the shallow-water tint,
  deep-water color, and absorption coefficients together. Start with a
  narrower range of brightness and saturation, then compare the result across
  multiple bodies of water.

- [x] **Preserve pixel-perfect spatial sampling.** Evaluate the final effect
  on the existing logical pixel grid and keep nearest-neighbor sampling for
  the pixel-art atlas. Allow depth values and lighting calculations to remain
  continuous internally.

- [x] **Verify depth interpolation across chunk boundaries.** Sample the
  continuous depth field smoothly using the existing one-tile border. Keep the
  water mask and shoreline cutouts separate from depth interpolation to avoid
  color leaking onto land. Inspect wet/dry boundaries and adjacent chunks,
  including when neighboring chunks are unloaded.

#### Surface motion

- [x] **Reduce directional sine wave influence.** Lower the amplitude of the
  current waves and compare their contribution independently. Keep their
  world-space coordinates and shared clock so the surface remains stable when
  the camera moves.

- [x] **Experiment with multi-scale surface variation.** Add one or two subtle
  procedural noise layers at different scales and speeds. Use them to perturb
  the wave slopes or surface normals, and compare the visual result against
  the existing sine-wave model before choosing a default.

- [x] **Break repetitive wave interference patterns.** Test a small
  world-space distortion of the wave sampling coordinates, or vary wave
  directions and frequencies. Keep the distortion continuous across chunks
  and avoid excessive motion.

- [x] **Reduce specular highlight intensity.** Expose highlight intensity and
  the parameter controlling its width. Adjust both while viewing shallow and
  deep water, so highlights do not appear as bright objects floating above the
  surface.

- [x] **Investigate the moving oval patterns.** Compare the surface with the
  atlas animation, wave normals, and specular highlights enabled individually.
  Use the comparison to identify the source of the shapes before replacing
  any part of the shader.

#### Debug tools

- [x] **Toggle atlas animation.** Add a control that switches between the
  animated atlas and a fixed frame without rebuilding textures.

- [x] **Toggle procedural surface animation.** Allow the wave time to be
  paused independently from the atlas animation. Preserve the current wave
  phase when pausing.

- [x] **Toggle specular highlights.** Add a switch that removes the specular
  contribution while leaving depth shading and surface motion available.

- [x] **Toggle depth absorption.** Provide a comparison mode that disables
  depth-based attenuation while keeping the water mask and other effects.

- [x] **Adjust absorption coefficients.** Expose the RGB coefficients and
  relevant depth range in the existing Water debug panel. Apply changes to
  the material without regenerating chunks.

- [x] **Preview surface normals.** Add a debug view that maps the normal
  components to RGB, making large gradients, repeated shapes, and seams
  visible.

- [x] **Compare shading models.** Keep a temporary switch between the
  existing banded model and the continuous model. Use the same seed, camera
  position, and lighting settings for comparison.

#### Validation

- [x] **Inspect depth transitions.** Verify that shallow water gradually
  becomes deeper without prominent nested color bands or visible seams.

- [x] **Inspect surface motion.** Check that highlights appear subtle and
  irregular during motion, without repeated oval shapes dominating the lake.

- [x] **Repeat the camera stability test.** With animation paused, move the
  camera across chunk boundaries and compare aligned overlapping pixels.
  Investigate any changes introduced by the new shader.

- [x] **Check representative scenes.** Compare narrow rivers, small ponds,
  large lakes, diagonal shorelines, and areas crossing chunk boundaries.

- [x] **Record a baseline before Phase 4.** Save screenshots or a short
  recording and measure frame time with identical settings before and after
  the refinement.

### Stage 4 — Refraction and optional caustics

- [x] Produce a pre-water scene texture containing the underwater floor and eligible background layers. If the floor is shaded directly in the water material, retain that as the simpler comparison.
- [x] Sample the scene/floor with UV offsets derived from water normals, scaled by depth and refraction strength.
- [x] Reject or clamp displaced samples that cross the shoreline; use the undistorted sample when necessary.
- [x] Render water after the source texture is complete, using a distinct output attachment. Never sample from the same attachment currently being written.
- [x] Add optional caustic-like light patterns on the floor, fading with depth. A procedural approximation is sufficient; label it as such.
- [x] Quantize offsets and sampling to the virtual pixel grid, using nearest filtering for pixel-art textures.

See [refraction design](terrain.md#refraction) and [Stage 4 measurements](benchmark/water.md#water-refraction).

Use the existing camera/render-to-texture approach where possible. A custom render pass is justified when explicit scene-color access or reflection composition requires it. Adapt the relevant Bevy 2D render schedule rather than copying a 3D example verbatim.

Acceptance: shallow water reveals and distorts the floor subtly; dry terrain and foreground layers are not unintentionally distorted. Refraction does not blur the art or sample stale scene data.

### Stage 5 — Hardware ray-traced reflections

This is an explicit technical experiment, not a euphemism for screen-space reflections or sprite mirroring. The objective is to trace rays against actual scene geometry on a supported native GPU and shade their intersections.

#### 5.1 Compatibility spike (run early)

- [x] Check the pinned Bevy/wgpu versions for experimental ray query, acceleration-structure APIs and shader support.
- [x] Determine whether the feature can be enabled through the existing renderer's device initialization. Request it only on supported adapters; adapter support alone does not mean it is enabled on the logical device.
- [x] Start with Vulkan if supported by the target dependency versions. Verify the actual adapter and driver. The user's RTX 5060 is a useful test target, but hardware branding alone is not proof of API compatibility.
- [x] Build an isolated one-ray/one-triangle test using a bottom-level acceleration structure (BLAS), a top-level acceleration structure (TLAS), and shader ray queries.
- [x] Validate hit/miss colors, intersection distance and object identity before integrating any art.
- [x] Record the exact crate versions, enabled features, backend and testing results.

Recent wgpu documentation exposes experimental ray queries on native Vulkan. APIs and backend support vary by release. Bevy's Solari example provides useful reference for 3D ray-tracing integration; it is not a drop-in 2D reflection solution.

#### 5.2 Build a small reflection scene

The game remains 2D. A hidden 2.5D representation gives the rays something geometrically meaningful to intersect.

- [x] Define a consistent coordinate mapping: game world X/Y maps to a horizontal plane, with a separate height axis.
- [x] Represent nearby rocks, tall vegetation and raised banks with crossed opaque geometry and explicit heights.
- [x] Maintain stable material/object identifiers and use barycentric coordinates for solid proxy shading.
- [x] Build reusable BLAS for repeated proxy types; update TLAS instances when relevant chunks load/unload or objects change. Avoid rebuilding static geometry every frame.
- [x] Limit the reflection scene to nearby chunks plus a buffer around the camera. Do not inject proxies into the visible 2D terrain pass.

Begin with one recognizable asymmetric object and a fixed water patch before integrating procedural chunks.

#### 5.3 Ray generation and compositing

For each eligible water sample:

1. Reconstruct the world-space surface position.
2. Derive the surface normal from the wave model.
3. Compute the incident direction from the chosen virtual view direction and reflect it around the normal.
4. Offset the ray origin by an appropriate epsilon and trace a bounded ray against the TLAS.
5. Shade the hit using the proxy material, or use a sky/environment color on a miss.
6. Store the reflection color in a dedicated texture and composite it with depth tint, Fresnel weighting, refraction and foam.

An exactly overhead camera viewing a flat water surface reflects primarily the sky. To obtain readable reflections of shoreline objects, evaluate a controlled stylized oblique virtual view direction, plausible proxy heights and small wave-normal variations. This introduces an artistic approximation and should be documented. Verify with a test object that the reflection responds coherently to object position and view changes.

Start with one ray per reflection texel and one bounce. Additional rays, rough reflection sampling and denoising are optional follow-up measurements. Reflection energy and compositing should stay bounded; do not simply add unbounded bright colors.

Run the reflection pass before the water composition and after acceleration structures are ready. Evaluate full virtual resolution, half resolution and quarter resolution (dimensions, not pixel count), sampling only water where practical. Preserve the final pixel grid when upscaling.

#### 5.4 Reflection modes

Implemented in [hardware reflections](terrain.md#hardware-reflections).
See [GPU checks and measurements](benchmark/water.md#water-reflections).

| Mode | Behavior |
| --- | --- |
| Off | Depth, waves, foam and refraction still function |
| Environment | Sky tint and directional highlights; no scene-ray tracing |
| Hardware ray query | Real ray intersections with the auxiliary scene, when supported |

An optional CPU/software or compute-shader grid traversal implementation may serve as a separate ray-based comparison. Do not label it as hardware ray tracing. Screen-space reflections and SDF ray marching are also distinct techniques and are not substitutes for completing the hardware experiment.

Acceptance: the ray-query mode returns real geometry hits and changes when a proxy is moved or removed. A supported scene object outside the main camera's visible image but within the reflection scene can contribute to the reflection. Clearly record unsupported hardware/backend results instead of claiming successful implementation based only on compilation.

### Stage 6 — Presentation and quality controls

- [x] Preserve the current logical resolution, nearest-neighbor presentation and integer scaling.
- [x] Use world-space pixel quantization for wave normals, foam and refraction; evaluate independent reflection resolution.
- [x] Make effects composable and independently toggleable.
- [x] Keep the continuous depth palette and original land cutouts.
- [x] Evaluate optional bloom on selected glints. Keep the tested water-only glow off by default.

See [water quality controls](terrain.md#water-quality-controls),
[inspection views](experiments/water-inspection.png) and
[glow measurements](benchmark/water.md#water-presentation).

After comparison, the retained build uses smooth waves, continuous depth and
pixel-grid presentation. The depth-band comparison, 12/24 Hz motion and
glint glow were removed. Hardware reflections use half resolution, selectable
alongside Environment and Off in the debug menu. Full and quarter resolution,
direct presentation and the previous launch flags remain part of the historical
benchmark record.

## 4. Debug and diagnostics

Extend the existing optional `debug-tools` feature and F3 development interface with a Water panel. Egui remains exclusively a debug tool. All water settings and rendering must operate without egui.

| Group | Controls / metrics |
| --- | --- |
| Depth | Color ramp, depth range, floor visibility |
| Waves | Amplitude, frequency, speed, direction, temporal/spatial quantization |
| Shore | Foam width, intensity, pulse speed, distance-field radius |
| Refraction | Strength, depth falloff, caustics toggle |
| Reflections | Requested/effective mode, resolution, maximum distance, view angle, roughness |
| Diagnostics | Adapter/backend, capability status, visible water chunks, reflection proxy count, generation/upload time, frame time, GPU pass timings when supported |
| Debug views | Mask, depth, shoreline distance, normals, reflection hit/miss, reflection texture |

Keep render settings live-adjustable without regenerating terrain. Settings that change the derived data (e.g. distance-field radius) should invalidate only the relevant water data, unless the world generator's own water threshold changes. Bound histories and distinguish unavailable GPU timings from zero cost.

## 5. Initial experiment settings

These are suggested starting points, not finalized artistic requirements or measured performance claims.

| Parameter | Initial setting |
| --- | --- |
| Water level | Existing terrain threshold (0.40 in AGENTS.md example) |
| Foam width | 1–3 logical pixels, then tune |
| Distance-field radius | 2–4 tiles initially |
| Waves | 2–3 directional sine components |
| Surface sampling | 1 logical pixel |
| Animation quantization | Off by default; compare 12/24 updates per second |
| Refraction | Small 0–2 logical pixel offsets, depth-dependent |
| Reflection samples | 1 ray per reflection texel, one bounce |
| Reflection resolution | Half virtual width and height initially; compare full and quarter |
| Reflection maximum distance | Configurable; start at 16 tiles |
| Default reflection mode | Environment unless the hardware experiment is enabled and validated |

## 6. Validation and performance

### Correctness

- [x] Unit test depth mapping, mask handling and distance-field behavior for simple shore shapes.
- [x] Test the same chunk regenerated with different loading order and the same seed/configuration.
- [x] Test negative coordinates, diagonal shores, entirely wet/dry chunks and neighboring chunks with different load/unload order.
- [x] Move the camera across boundaries and inspect wave phase, foam, reflections and refraction.
- [x] Test different window sizes and integer scaling; verify stable pixel edges.
- [x] Test reflection mode fallback when the device feature is unavailable.
- [x] Run formatting, lint and tests. Check native builds with and without `debug-tools`.

### Benchmark protocol

Use the same seed, camera route, viewport, virtual resolution, loaded chunk radius, build profile, GPU and driver for each run. Warm up shaders/pipelines and collect a fixed-duration sample. Record median and p95 frame time; report CPU and GPU pass durations separately when supported.

Compare incrementally:

1. Original static terrain/water.
2. Depth + waves.
3. Depth + waves + foam.
4. Full base water with refraction and optional caustics.
5. Full base water + hardware ray-query reflections at each selected resolution.

Additionally record peak resource memory where available, chunk derivation/upload cost, BLAS/TLAS build/update time and proxy instance count. Evaluate camera traversal over a water-heavy area and a mostly dry area. Profile release builds with debug UI disabled; compare the debug-enabled build separately if needed.

Use 60 FPS (16.67 ms per frame) as an initial reference target on the selected test machine, not a guaranteed acceptance threshold. Choose quality settings based on measurements and visual comparisons rather than an assumed ray budget.

## 7. Milestone completion criteria

- [x] Water integrates with the existing deterministic, streamed terrain.
- [x] Shallow and deep water are distinguishable, with stable waves and shore effects.
- [x] Refraction and subtle highlights preserve pixel-art readability.
- [x] Hardware ray-query reflections demonstrated on native NVIDIA Vulkan with an off-screen tree and streamed terrain.
- [x] Normal gameplay rendering remains functional with reflections disabled or unsupported.
- [x] Water effects can be inspected and tuned using the optional debug tools.
- [x] Performance and visual comparisons are recorded with reproducible conditions in project documentation.
- [x] No player, general-purpose particle system or full fluid simulation is required.

After this milestone, continue with ambient particles. Later, the character controller and interaction systems can emit local ripple/splash events to extend the water renderer without replacing it.

## 8. References

Use the examples matching the project's pinned Bevy release; the live examples and upstream main branch may expose newer APIs.

- [Project guidelines (AGENTS.md)](https://chatgpt.com/library?file_id=libfile_625cebfcf3f48191be15ca848cb3e645&account_id=personal) — project conventions, world data and rendering constraints.
- [Bevy — Material 2D](https://bevy.org/examples/shaders/shader-material-2d/) — custom 2D shaders and materials.
- [Bevy — Animated Shader](https://bevy.org/examples/shaders/animate-shader/) — time-driven GPU animation.
- [Bevy — Pixel Grid Snapping](https://bevy.org/examples/2d-rendering/pixel-grid-snap/) — virtual-resolution presentation.
- [Bevy — Custom Post Processing](https://bevy.org/examples/shaders/custom-post-processing/) — render-pass setup and scene-color access; adapt to the 2D pipeline.
- [Bevy — Tilemap Chunk](https://bevy.org/examples/2d-rendering/tilemap-chunk/) — chunk-oriented rendering reference.
- [wgpu — Features](https://docs.rs/wgpu/latest/wgpu/struct.Features.html) — experimental ray-query feature and platform support; check the pinned version.
- [Bevy — Solari source example](https://github.com/bevyengine/bevy/blob/main/examples/3d/solari.rs) — reference for native 3D ray-tracing integration, not a ready-made 2D solution.
- [Bevy — Compute Shader Game of Life](https://github.com/bevyengine/bevy/blob/main/examples/shader/compute_shader_game_of_life.rs) — future compute-based surface/particle experiments.
- [Bevy — 2D Bloom](https://bevy.org/examples/2d-rendering/bloom-2d/) — optional emissive highlights.
