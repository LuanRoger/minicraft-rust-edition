# Minicraft Rust Edition — Environmental Particles Implementation Plan

**Status:** Proposed technical milestone  
**Prerequisites:** Streamed procedural terrain, pixel-perfect presentation, water rendering, celestial lighting, cloud shadows, object shadows and global illumination.  
**Scope:** GPU-driven environmental effects, independent of the player.

## 1. Objectives and constraints

Build a GPU-first particle system that makes the existing world feel alive without compromising its retro pixel-art identity. Use Bevy's renderer and wgpu device rather than building a separate engine or creating a second graphics device. Keep the CPU responsible for world lifecycle, configuration and coarse scheduling; keep individual particle state, simulation, visibility and draw counts on the GPU.

The first effects are leaves, pollen/dust, fireflies and manually controlled rain, including rain impacts on land and water. Player-generated effects, a complete weather system, fluid simulation, particle-particle collisions and a general-purpose effect editor are out of scope.

Use existing authorized sprites and palettes wherever suitable. Preserve the current water appearance, lighting composition and camera stability. Do not introduce a separate world clock, chunk manager or lighting model. Egui remains exclusively a development tool.

The proposed default is a small custom GPU particle implementation, with Bevy Hanabi as a reference and optional comparison. Do not add Hanabi as a mandatory dependency unless a compatibility and integration spike demonstrates a concrete advantage.

## 2. Phase 0 — Inspect the renderer and establish a baseline

- [x] **Inspect actual dependencies and capabilities.** Read Cargo.toml and Cargo.lock; identify the pinned Bevy/wgpu versions, active backend, adapter, enabled device features and limits. Check compute support, storage-buffer limits, indirect drawing, workgroup limits, texture formats and timestamp queries. Do not assume a feature is enabled merely because the adapter advertises it.
- [x] **Map existing rendering resources.** Identify the logical world target, presentation camera, world-to-texture mapping, atlas, lighting textures, cloud transmittance, terrain/water masks, height data, ray-tracing resources and render scheduling. Record which resources are available before and after water composition.
- [x] **Check reuse opportunities.** Prefer existing extraction, bind-group preparation, shader utilities, GPU diagnostics and chunk lifecycle notifications. Reuse the existing wind state if available, but distinguish ground wind from cloud-layer velocity.
- [x] **Build a minimal compatibility spike.** On the existing render device, dispatch a compute shader that writes particle positions into a storage buffer and render a handful of quads from that buffer. Verify compute-to-render ordering, pipeline readiness and correct logical pixel alignment. No per-frame readback is needed.
- [x] **Record baseline performance.** Capture a fixed seed, camera route, time of day, water/reflection/GI settings, virtual resolution, loaded chunk radius, adapter and driver. Measure release-build median and p95 frame time and existing GPU pass timings. Include dense vegetation and water-heavy scenes.

Deliverable: a working compute-to-draw spike and a documented compatibility decision. If compute or indirect drawing is unavailable, expose the effective mode and use a bounded simpler path; do not silently claim GPU-driven execution.

See the [Phase 0 compatibility and baseline report](benchmark/particles.md).

## 3. Phase 1 — Persistent GPU simulation

### 3.1 Data contract

Start with a compact, explicitly aligned array-of-structures layout. The following is a conceptual WGSL storage-buffer record, not a required Rust API:

```wgsl
struct Particle {
    position: vec2<f32>,
    velocity: vec2<f32>,
    height: f32,
    vertical_velocity: f32,
    age: f32,
    lifetime: f32,
    rotation: f32,
    angular_velocity: f32,
    size: f32,
    seed: u32,
    color: vec4<f32>,
};
```

This layout has a 64-byte stride. 65,536 records require 4 MiB; 262,144 require 16 MiB for one state buffer, excluding auxiliary buffers and any second state buffer. Keep effect ID, flags and emitter identity in a separate metadata buffer initially, or revise the record explicitly. Verify host/shader alignment with layout tests and the project's existing shader serialization utilities. Do not assume arbitrary Rust structs match WGSL layout.

Position is on the horizontal world plane; height is a separate physical/visual axis. Bevy render-order Z is not physical height. Use the same coordinate convention as water and shadow proxies. For very large streamed worlds, reuse the existing origin-rebasing strategy or store region-relative positions with stable region coordinates; avoid precision loss from large f32 world positions.

### 3.2 Allocation and lifetime

- [x] **Allocate bounded persistent pools.** Begin with 65,536 slots, configurable at initialization. Separate effect budgets so rain cannot starve leaves or fireflies. Allocate STORAGE usage and additional COPY/INDIRECT usages only where needed. Avoid reallocating each frame.
- [x] **Implement a simple fixed-slot baseline.** Give each slot an active flag or lifetime sentinel. Dispatch over capacity and skip inactive records. Use this baseline to validate behavior before adding a free list or compacted active list.
- [x] **Implement safe GPU spawning.** Upload bounded emitter requests, derive spawn counts from rate × elapsed time with fractional carry, and assign unique slots. An initial per-effect ring with explicit overwrite/drop policy is acceptable; later compare a GPU free list or scan-based allocation. Separate spawn and recycle passes when necessary; never let two invocations write the same slot concurrently. Track dropped spawns and overflow.
- [x] **Implement independent random streams.** Hash world seed, stable emitter ID, spawn sequence and particle slot/generation. Avoid using frame number or camera position as the sole seed. Reproducibility is expected for a fixed configuration and timestep sequence, not bit-identical results across every GPU vendor.
- [x] **Update particle state on the GPU.** Advance age, integrate forces, update rotation and retire expired particles. Use in-place updates only when each invocation owns its record and no other invocation reads a concurrently modified value; otherwise use ping-pong buffers.

### 3.3 Time integration

Use a fixed simulation timestep, initially 1/60 s, with a CPU-side accumulator and at most four substeps per rendered frame. Record dropped simulation time if the cap is reached. Pause and single-step must work independently of rendering. The celestial clock may be accelerated without accelerating particle physics unless explicitly requested.

A simple stable drag model is:

```wgsl
let drag_factor = 1.0 - exp(-drag * dt);
velocity += (target_wind - velocity) * drag_factor;
velocity += external_acceleration * dt;
position += velocity * dt;
vertical_velocity += gravity * dt;
height += vertical_velocity * dt;
```

Use consistent world units per second. Gravity is negative if height increases upward. Keep simulation continuous; do not round position or velocity to the pixel grid. Start with workgroup size 64 and compare 128/256 only within device limits. Dispatch ceil(count/workgroup_size) and guard out-of-range invocations.

Acceptance: particles spawn, move, expire and reuse capacity without races, unbounded growth, frame-dependent rates or CPU readback. A paused simulation remains visually stable when the camera moves.

### 3.4 Run the simulation demo

```sh
cargo run --release --locked -- --particles
cargo run --release --locked --features debug-tools -- --particles=64
cargo test --locked gpu_spawns_moves_pauses_expires_and_reuses_slots -- --ignored
```

Phase 4 replaces the fixed demo emitters with streamed sites. **P** pauses
or resumes simulation; **O** advances one 1/60 s tick while paused. The pause
log includes cumulative simulation time dropped by the four-tick frame cap.
Capacity defaults to 65,536 slots (4 MiB of particle state); an even capacity
from 2 to 262,144 can be set at launch. Unsupported devices log that the
simulation is off. The Phase 0 `--particle-spike` flag remains available.

The original demo used two emitter rings. Phase 4 partitions them by
effect and submits staggered fixed-tick requests. One GPU invocation owns each slot for all
substeps in a frame: it retires expired records and handles its share of the
ring request. Requests to occupied slots are dropped; requests larger than
an effect's budget are truncated. Separate GPU counters track both cases
per effect and reset, along with state and spawn sequences, on seed change.
The native Vulkan test uses readback to check those counters and the actual
particle layout and lifecycle. The game does not read back simulation state.

The original Phase 1 demo used a fixed-count draw into the Phase 0 world
pass. Its paused particle silhouettes were checked on RTX 5060/Vulkan
across the X=0 chunk boundary. Phase 2 extends that pass with rotated
atlas sprites and GPU visibility; the fixed-count path remains available.

## 4. Phase 2 — GPU-driven rendering

- [x] **Render instanced quads.** Use shared quad geometry or vertex-index-generated corners. Fetch particle data using instance index; derive size, rotation, atlas UV and projected position in the vertex shader. Use existing Bevy render phases or an explicit compatible draw pass, depending on the current renderer.
- [x] **Implement atlas sampling.** Use nearest filtering for pixel-art assets, correct UV bounds and padding where necessary. Store frame/variant indices in effect metadata. Avoid per-particle material instances and texture bindings.
- [x] **Establish a fixed-capacity drawing baseline.** Draw bounded instances and discard inactive ones safely, then measure wasted vertex work. Do not rely on fragment discard alone to eliminate offscreen vertex processing.
- [x] **Add GPU visibility compaction.** Test each live particle against expanded camera bounds including sprite extent and projected height. Append visible indices into bounded per-batch buffers using atomic counters; compare workgroup-local compaction if global atomic contention becomes measurable. Reset counters in a separate ordered pass. Clamp writes and record overflow.
- [x] **Generate indirect arguments.** Write a non-indexed draw argument record (`vertex_count`, `instance_count`, `first_vertex`, `first_instance`) or the correct indexed equivalent. Finalize instance count in a separate dispatch after compaction; clamp it to capacity. Start with first_instance = 0 to avoid optional indirect-first-instance requirements. Use STORAGE | INDIRECT buffer usage as appropriate. No CPU count readback is required.
- [x] **Batch by compositing behavior.** Separate alpha-cutout leaves, translucent dust/rain and additive emission when needed. Use depth testing or existing sprite occlusion data for cutouts. For translucent particles, compare coarse depth buckets, sorting visible indices or a documented approximate order. Do not assume ordinary alpha blending is order-independent.
- [x] **Schedule GPU work explicitly.** Extract environment and emitter changes, prepare buffers/bind groups, reset counters, spawn/simulate, compact, finalize arguments, then draw. Use the existing render schedule/graph and command encoder boundaries. A simulation pass must execute once per simulation step, not once per camera or view. Skip safely while pipelines are compiling.

Acceptance: visible particles render from GPU-resident data, indirect counts match visible instances, multiple cameras do not advance simulation twice, and no synchronous GPU readback occurs in the normal path.

`--particles` selects compacted indirect rendering when supported.
Add `--particle-direct` to force the fixed-count comparison, which is also
the fallback on compute devices without the required indirect/storage support.
See the [Phase 2 renderer comparison](benchmark/particles.md#phase-2-renderer-comparison).

The demo uses one nearest-sampled texture array of original masks. A fixed
style table maps the first half of the pool to cutouts and alternates
the remaining slots between translucent and additive sprites. Each batch has
one atlas layer and uses Bevy's existing 2D depth attachment. Cutouts write
depth; the blended batches only test depth. All three draw above the flat
terrain/water mesh. Height-aware canopy occlusion is still Phase 5.
Batch order is cutout → alpha → additive; there is no sorting within a
batch. The current translucent particles share one tint, so overlap within
that batch does not depend on append order. Mixed-tint translucent effects
will need an explicit ordering policy.

Simulation runs once in the render schedule. Each marked terrain view
uses its own projection to reset, compact, finalize, and consume the
shared scratch buffers in order inside `Core2d`. The scratch list has
room for an entire effect budget per batch; writing beyond a list's
capacity increments a GPU overflow counter. The native Vulkan test
checks indirect counts and indices for different projections, edge
extent, projected height, empty visibility, and forced overflow:

```sh
cargo test --locked gpu_compacts_finalizes_and_resets_per_view -- --ignored
```

## 5. Phase 3 — Shared wind and turbulence

- [x] **Reuse the environmental wind state.** Derive ground-level wind from the existing cloud/environment configuration when appropriate. Keep altitude-dependent multipliers and gusts configurable; cloud advection speed need not equal leaf velocity.
- [x] **Implement world-space turbulence.** Start with two smoothly varying noise scales. Use a scalar noise potential N and a two-dimensional curl field `v = (dN/dy, -dN/dx)`. Evaluate derivatives analytically if the noise implementation supports them, or use central differences with a documented epsilon. This creates a divergence-free continuous field in the ideal derivative model; discrete sampling is approximate.
- [x] **Avoid recognizable repeating motion.** Advect noise slowly in time, combine independent scales and vary particle response rather than giving each particle an unrelated random direction every frame. Avoid repeating oval patterns similar to those previously observed in the water shader.
- [x] **Compare direct evaluation with a shared GPU field.** Initially evaluate noise per particle. As an alternative, generate a low-resolution RG vector texture in compute, update at 15–30 Hz and interpolate during simulation. Test format/filtering support. Anchor the field in world space; if camera-centered, include a margin and preserve overlap during movement. Do not restart its phase on chunk load.
- [x] **Expose wind response per effect.** Configure drag, turbulence amplitude, gravity and terminal speed. Use smooth gust envelopes and bounded forces to avoid numerical instability.

Acceptance: neighboring particles respond coherently to wind but follow varied trajectories. Camera movement and chunk boundaries do not change the wind at a fixed world position and time.

`--particles` evaluates curl directly. It uses analytical derivatives of
two independently seeded, quintic-interpolated scalar potentials with 112 px
and 43 px wavelengths. The potentials advect in different directions on the
fixed particle clock. Stable per-particle sensitivity, smooth gusts, and
different effect responses vary trajectories without randomizing direction
every frame. Moving the camera or loading chunks does not change the field.
Pausing or stepping particles also pauses or steps turbulence.

Ground velocity defaults to 65% of the configured cloud wind vector.
Cloud displacement, pause, and celestial playback speed do not drive
particle wind. With `debug-tools`, **F6 → Particle wind** exposes live
ground scale, altitude gain, gust strength, and each emitter group's drag,
turbulence, gravity and terminal speed. Target horizontal wind is capped
at 48 px/s; vertical velocity is clamped to each effect's terminal speed.

`--particle-wind-field` opts into the comparison path. It caches 20 Hz
samples of the same field in a world-origin-aligned 64 × 64 texture array,
using RG channels of filterable, storage-capable `Rgba16Float`. Three time
slices cover a four-tick catch-up frame. It interpolates in space and time
and blends back to direct evaluation before the texture edge. Devices
without the required format/limits fall back to direct evaluation. See the
[wind comparison](benchmark/particles.md#phase-3-wind-comparison).

## 6. Phase 4 — Environmental emission and streaming

- [x] **Extract emission sites from existing chunk data.** Use tree positions and canopy dimensions for leaves, vegetation/terrain classification for pollen and dust, and suitable vegetation near water for fireflies. Avoid creating an ECS entity per particle or per tree emitter when a packed chunk buffer suffices.
- [x] **Define stable emitter identity.** Derive IDs from world seed, global object coordinates, asset variant and effect type. Include a world-generation revision so stale asynchronous results cannot emit into a regenerated world.
- [x] **Upload only changed emitter data.** Maintain bounded GPU emitter tables or region ranges. Reuse chunk load/unload notifications. Retire emitter records safely when chunks unload; already spawned particles may finish their lifetime if inside the simulation region.
- [x] **Separate simulation and visibility regions.** Use a camera-adjacent active region with a guard band based on maximum expected travel distance and lifetime. Add hysteresis to avoid churn. Offscreen particles can remain alive inside this region; visible culling must not reset their state.
- [x] **Control density and spawn budgets.** Define rates in particles per second per emitter or per world area. Apply deterministic sampling, effect budgets and time-of-day envelopes. Avoid emitting all particles at once when a chunk loads; stagger initial phases or warm up a bounded subset.
- [x] **Implement regeneration behavior.** On seed change, invalidate old emitter requests, clear or retire incompatible particles, reset relevant counters and rebuild only affected resources. Ordinary camera motion must not trigger a global reset.

Acceptance: moving through a dense forest does not produce sudden bursts, missing regions or persistent particles from a previous world. Emission density remains stable across frame rates.

`--particles` samples the actual streamed terrain. The current cutout,
translucent and additive sprites exercise the three site types; the finished
leaf, pollen and firefly behaviors are Phase 7. Chunk workers select one
representative per 8 × 8 tile cell per style using a 64-bit ID derived from
signed global tile coordinates, seed, generation revision, variant and style.
Tree sites use the shadow proxy's 6 px radius and 44 px height. Vegetation
and sand supply dust sites; grass next to water supplies night sites.

Each chunk owns a page of up to 192 records, indexed by Euclidean modulo
of the resident square's width. The 25 pages use 115,200 bytes on the GPU.
Only new pages upload; unloaded pages immediately stop issuing requests.
Live records contain their own state, so reusing a page cannot redirect them.
World changes reset the simulation even while paused. Elevation view
suppresses emission, and the default game skips site extraction entirely.

Each site gets a stable phase in a three-second cycle. At its tick a seeded
sample accepts 55% of canopy requests, 15–85% of dust requests from night
to day, and up to 80% of shoreline requests at night (zero in daylight).
There is no backlog on load. Each style can submit eight sites per tick.
Cutouts own half the slots and the other styles split the remainder.
The active bounds follow the logical viewport with 64 px hysteresis and a
256 px travel margin; an additional 192 px allows existing particles to
drift before retirement. Visibility culling alone never resets state.

## 7. Phase 5 — Pixel-perfect presentation and depth

- [x] **Reuse the logical world render target.** Render particle silhouettes at the same virtual resolution as terrain and sprites. Preserve integer-scale presentation and nearest-neighbor sampling. Keep debug UI outside this target.
- [x] **Quantize only presentation.** Project continuous world position and physical height using the existing camera mapping, then optionally snap the rendered center to logical pixel centers. Avoid snapping simulation state or individual rotated vertices independently. Compare native low-resolution rasterization with explicit center snapping.
- [x] **Compare rotation strategies.** The default samples eight orientations for cutouts; native continuous rotation is available for comparison. Authored flipbooks remain an option once the final leaf sprites exist.
- [x] **Support optional stepped animation.** Compare continuous rotation timing with 12/24 Hz sampling of visual orientation; simulation and movement remain independent of the visual rate.
- [x] **Integrate object occlusion.** Reuse the terrain relief atlas and packed tile orientation. Hide particles behind foreground sprite pixels below the receiver height; let higher particles pass above.
- [x] **Handle water layering.** The current airborne batches draw after water. Submerged and contact effects will need their own passes when introduced. Particles do not contribute to refraction inputs or reflection proxies.

Acceptance: leaves retain crisp edges, particles pass coherently around objects, and camera motion does not introduce swimming or inconsistent pixel sizes.

```sh
cargo run --release --locked -- --particles
cargo run --release --locked -- --particles --particle-smooth
cargo run --release --locked -- --particles --particle-visual-hz=12
cargo run --release --locked -- --particles --particle-visual-hz=24
```

The default snaps the projected center and rotates UVs inside a fixed quad.
Eight orientations bound silhouette changes to an angle transition, like a
generated flipbook reusing one mask. Continuous native rasterization rotates
the mesh and retains subpixel centers; even at a fixed angle, movement can
then change coverage on the logical grid. The 12/24 Hz options sample the
angle using particle age and a seed-derived phase; they do not hold or
quantize position. Stay with eight orientations and the default visual
cadence for the placeholder cutouts. Revisit authored flipbooks with Phase 7
art.

The particle pass reads a compact 1.56 MiB table of signed, tagged chunk
pages containing the same quadrant IDs and orientation flags as the terrain.
It reuses the relief texture without copying the atlas or changing terrain
materials. The lookup uses the projected fragment pixel; the ground-plane Y
of the particle is compared to the sprite's tile-center foot (south is in
front, with half-tile tolerance). Physical particle height must be below
the relief texel's height for that pixel to occlude it. This is a
height-aware flat-sprite approximation, not a volumetric canopy test.
Missing chunks contribute no occlusion; no synchronous readback is used.
The particle path requires fragment-stage storage support for the table.
The Phase 0 marker spike has its original compatibility checks.

On RTX 5060/Vulkan, paused cutout pixels matched exactly in the overlapping
area after an 88 px camera move across X=0, in both the default mode and
continuous rasterization with 12 Hz orientation sampling. The 24 Hz option
was exercised with fixed draw in the debug build. The comparison isolates
particle silhouettes; it does not compare the animated water and lighting
pixels. The native GPU test covers foreground order, relief height,
mirrored silhouettes, and missing pages at signed coordinates:

```sh
cargo test --locked gpu_occlusion_uses_signed_pages_silhouettes_and_height -- --ignored
```

## 8. Phase 6 — Lighting and emission integration

- [x] **Reuse existing lighting inputs.** Sample ambient, solar/lunar contributions, geometric visibility, cloud transmittance and indirect illumination from the existing renderer. Identify whether textures store irradiance, visibility or already-lit color; never multiply particle albedo by an already-lit scene color as if it were irradiance.
- [x] **Define particle shading modes.** Support lit diffuse particles, unlit debug particles and emissive particles. A conceptual linear-space model is `color = albedo * (ambient + direct * visibility + indirect) + emission`. Apply each contribution once and preserve the renderer's alpha/premultiplication convention.
- [x] **Account for height limitations.** Project clouds from physical particle height. Fade ground geometric visibility towards fully visible over the first 44 px of height; GI still samples the ground transport field.
- [x] **Integrate emissive fireflies.** Write bounded HDR emission before existing bloom/tonemapping. Keep the core sprite pixelated, with a post-bloom comparison.
- [x] **Experiment with actual light injection.** Compare 0, 8 and 32 GPU-selected contributors using a bounded emissive texture. Apply local illumination to terrain separately from visual emission.
- [x] **Preserve reflection behavior.** Keep transient particles out of BLAS/TLAS, reflection and refraction inputs.

Acceptance: particles respond to day/night and cloud shadows, fireflies remain visible without washing out the scene, and existing water/GI appearance is unchanged when particles are disabled.

With `--particles`, cutout and translucent sprites share the terrain's
linear lighting functions and textures. The shadow texture stores occlusion
channels; the GI texture supplies diffuse bounce energy. Neither is
already-lit scene color. Ambient, direct/visibility, and local/indirect
irradiance modulate particle albedo once. `--particle-unlit` restores raw
sprite colors. Phase 6 does not trace rays from individual particles.

The additive shoreline batch pulses in HDR before the existing bloom
pass and uses the same tonemapping as the scene. `--particle-pixel-glow`
draws particles after bloom and before tonemapping to compare crisp emission
without the particle halo. This does not disable bloom for the rest of
the scene.

`--particle-lights=0|8|32` sets the optional terrain-light budget (default
zero). The GPU selects nearby active fireflies in disjoint slot stripes.
Each stripe keeps its previous slot and generation seed with a 12 px
distance advantage. The resulting texture is a list of source positions
and powers; terrain evaluates bounded, normal-weighted direct irradiance
within 20 px. It does not feed the GI solver, cast new shadows, or reflect
in water. No CPU readback is used. See the
[night benchmark](benchmark/particles.md#phase-6-lighting-comparison).

## 9. Phase 7 — Implement the environmental effects

Use shared simulation/rendering infrastructure with effect-specific parameters and shader branches or batches. Avoid a separate general-purpose engine for each effect. All numerical values below are provisional artistic starting points in logical world pixels and seconds; adapt to actual world scale.

| Parameter | Leaves | Pollen/dust | Fireflies | Rain |
| --- | --- | --- | --- | --- |
| Sprite extent | 2–5 px | 1–2 px | 1–2 px core | 1 × 3–7 px |
| Lifetime | 3–8 s | 4–12 s | 5–15 s | 0.3–1.5 s |
| Horizontal speed | 4–14 px/s | 1–5 px/s | 2–8 px/s | Wind-dependent |
| Vertical behavior | Slow fall | Gentle drift | Hover | Fast fall |
| Blend | Cutout | Alpha | Emissive/additive | Alpha/cutout |
| Time envelope | Broad | Day-biased | Night-biased | Manual intensity |

### 7.1 Leaves

- [ ] Spawn from canopy regions rather than tree centers on the ground. Derive initial height from existing shadow caster metadata where available.
- [ ] Apply gravity, drag, flutter and bounded angular velocity. Add per-particle phase offsets and vary leaf sprites using deterministic seeds.
- [ ] On ground contact, either fade/retire or briefly settle with a small bounce. Do not accumulate permanent leaf litter in this milestone.
- [ ] Validate in dense forest, open terrain and at sunrise/sunset. Keep leaf density subtle enough not to obscure the original sprites.

### 7.2 Pollen and dust

- [ ] Emit sparse particles near vegetation or dry ground, with separate palette and density parameters. Use low gravity or a target hover height and smooth curl-noise drift.
- [ ] Fade in/out over lifetime using a smooth envelope. Avoid abrupt appearing pixels or identical blinking patterns. Sample existing lighting so particles become more visible in illuminated areas without inventing volumetric light shafts.
- [ ] Keep particle size and opacity small; compare with effects disabled to ensure the world does not appear noisy.

### 7.3 Fireflies

- [ ] Use a smooth night envelope derived from solar elevation or existing night factor; avoid hard time thresholds. Prefer vegetation-rich regions and optionally water-adjacent areas.
- [ ] Implement bounded wandering using a target velocity, curl noise and a weak attraction to an emitter region. Avoid unrestricted drift out of the active world.
- [ ] Implement independent pulse phases and smooth emission envelopes. Use stable random seeds to avoid synchronized blinking.
- [ ] Compare emission-only and bounded local-light/GI modes. Verify twilight transitions and bloom behavior.

### 7.4 Rain

- [ ] Implement manual intensity control with a smooth ramp. Spawn over an expanded world-space region so camera movement does not reveal an empty strip. Use virtual height and fast downward velocity, with horizontal wind drift.
- [ ] Orient short streak sprites along projected motion. Compare discrete orientations and a small flipbook; avoid excessive motion blur.
- [ ] Use rain as a stress test for simulation, collision, secondary emission and overdraw. Do not introduce full weather scheduling or wetness simulation yet.

## 10. Phase 8 — GPU collision and secondary effects

### 10.1 Surface queries

- [ ] **Reuse terrain/water data.** Determine whether existing per-chunk textures can be addressed from compute. If not, create a compact GPU-visible region lookup and surface texture containing valid/loaded status, water mask, material ID and physical surface height. Use nearest sampling for categorical data. Do not treat normalized procedural elevation as physical height without an explicit conversion.
- [ ] **Handle streaming boundaries.** Resolve global coordinates to loaded regions, including negative coordinates. Define a safe policy for missing data (retire or suspend particles), rather than treating unloaded terrain as solid land or water.
- [ ] **Detect crossing between steps.** For downward particles, compare previous and next height against the surface at the corresponding positions. Estimate impact fraction and interpolate the hit position. For rapidly moving particles or changing surface heights, evaluate bounded substeps or segment traversal. Avoid repeated impact events from the same particle.
- [ ] **Separate material responses.** Land impacts can spawn a small splash or dust effect; water impacts can emit droplets and a ripple event. Leaves may settle or retire. Avoid particle-particle collision and per-particle hardware ray tracing in the baseline.

### 10.2 GPU event pipeline

- [ ] **Implement bounded event buffers.** Store impact position, material/effect ID, intensity, timestamp and seed. Use an atomic append counter, capacity check and dropped-event metric. Reset counters in an ordered pass; never consume a counter that may exceed buffer capacity.
- [ ] **Consume events in a later pass.** Spawn secondary particles only after impact writes are complete. Use separate input/output event buffers or clear ownership rules. Prevent recursive emission chains and reserve a budget for secondary effects.
- [ ] **Integrate water ripples.** Reuse the existing water shader and world-space sampling. Begin with a bounded list of local ripple events or a GPU ripple texture. A damped radial wave is a suitable visual approximation: `A * exp(-decay * age) * envelope(distance - speed * age) * sin(frequency * (distance - speed * age))`. Limit radius and lifetime, clip to water, and add the perturbation to existing surface normals without replacing the refined wave model.
- [ ] **Scale ripple evaluation.** Do not loop over every rain impact for every water pixel at high density. Compare spatial bins, splatting into a bounded disturbance texture or a compute-based damped wave field. Use ping-pong textures for neighbor-dependent simulation. Maintain world-space continuity and guard bands across chunks.
- [ ] **Preserve water optics.** Feed ripple normals into existing specular/refraction/reflection paths where appropriate. Avoid reintroducing the repetitive moving oval highlights or discrete depth bands corrected in the water milestone. Limit perturbation amplitude and benchmark additional reflection cost.

Acceptance: rain produces a single correct impact per crossing, water ripples remain confined to wet surfaces, and overflow is handled without corruption or unbounded work.

## 11. Phase 9 — Debug tools, profiling and optimization

Extend the existing optional F3 egui tools. All core effects must work without the debug-tools feature.

- [ ] Provide per-effect toggles, density, lifetime, size, wind response, turbulence, gravity, opacity, emission, rain intensity and ripple strength. Changes to visual uniforms must not regenerate terrain.
- [ ] Provide simulation pause, single-step, reset and fixed-seed test modes. Expose requested/effective simulation and rendering modes, pool capacity and quality settings.
- [ ] Visualize emitter sites, wind vectors, simulation bounds, occlusion/height data, impact events and ripple field. Use existing debug overlays and avoid affecting the normal world pass.
- [ ] Report active/visible counts, spawned/retired/dropped particles, event overflow, draw calls, dispatch count, buffer memory and CPU/GPU pass timings where supported. Distinguish unavailable values from zero and estimates from measurements.
- [ ] Read counters asynchronously at a modest rate (e.g. 2–4 Hz), using staging buffers and the existing readback infrastructure. Never block the frame waiting for GPU completion. Disable diagnostic readback during baseline benchmarks.

### Benchmark protocol

Compare the same seed, camera path, time, weather intensity, resolution, lighting/water settings, hardware, driver and release build. Warm up pipelines, disable debug UI, and collect a fixed-duration sample (e.g. 30 seconds, three runs). Record median/p95 frame time and separate GPU simulation, compaction, draw, collision and ripple pass times when timestamps are supported. Record CPU submission cost, memory and dropped particles/events. Use the existing full-scene baseline rather than measuring particles in isolation only.

| Concurrent particle load | Purpose |
| ---: | --- |
| 1,024 | Light ambient scene |
| 4,096 | Typical experimental load |
| 16,384 | Dense scene |
| 65,536 | Stress test |
| 262,144 | Optional hardware limit experiment |

These are workloads, not visual density targets or guaranteed supported counts. Start with a provisional particle GPU budget of 1 ms for ordinary scenes and revise based on the existing full-frame budget. The existing 60 FPS reference corresponds to 16.67 ms per frame; do not claim that target is met without measurements.

### Optimization experiments, in order

1. Compare fixed-capacity simulation/draw against active-list compaction and indirect drawing. Keep the simpler path if compaction overhead dominates at low density.
2. Compare workgroup sizes 64/128/256, subject to device limits. Record actual timings rather than assuming larger groups are better.
3. Compare AoS with hot/cold split or SoA when profiling indicates memory bandwidth pressure. Avoid moving rarely updated color/metadata every step.
4. Compare direct curl-noise evaluation against a shared vector field. Measure field generation and sampling together.
5. Compare 30/60 Hz simulation for slow ambient effects, retaining appropriate interpolation and collision frequency for rain.
6. Reduce overdraw using smaller quads, effect density budgets, visibility culling and appropriate blending. Measure rain separately from leaves.
7. Evaluate spatial bins or region-based active lists if large pools spend substantial time processing irrelevant particles.
8. Evaluate optional quality scaling with hysteresis; reduce rain density, ripple resolution or GI injection before sacrificing the pixel-art silhouette. Keep benchmark settings fixed for comparisons.

## 12. Validation and completion criteria

- [ ] Run cargo fmt --check, cargo clippy and relevant cargo test commands. Check builds with and without debug-tools.
- [ ] Test host/shader buffer layout, capacity arithmetic, dispatch rounding, emitter IDs, time accumulation and coordinate conversion.
- [ ] Test zero particles, full pools, overflow, zero wind, extreme supported wind, pause, resume, large frame delta and world regeneration.
- [ ] Test chunk boundaries and negative coordinates, camera traversal, viewport resizing and multiple cameras if supported.
- [ ] Repeat the existing paused camera-alignment regression: freeze particles, wind, celestial time and water animation; move across chunks and compare overlapping aligned pixels. Investigate unexpected differences rather than assuming a screenshot match.
- [ ] Inspect a complete day/night cycle, dense forests, open ground, shoreline and rain-heavy scenes. Verify particle silhouettes, depth ordering, lighting and motion in recordings, not only screenshots.
- [ ] Verify that disabling particles restores the existing scene without stale emission, ripple or lighting contributions.
- [ ] Demonstrate GPU-resident simulation and instanced rendering; document indirect-draw results and any capability blockers. A compilation-only test is insufficient.
- [ ] Demonstrate leaves, pollen/dust, fireflies and rain with bounded secondary impacts. Preserve the existing pixel-perfect presentation and water appearance.
- [ ] Record visual comparisons and reproducible benchmark results. Select default quality settings from evidence rather than maximum achievable particle count.

After this milestone, implement the character controller and then character-driven interactions. Reuse the bounded emission/event interface for footsteps, splashes and local disturbances without requiring a redesign of the ambient particle system.

## 13. Technical references

Use the examples matching the pinned Bevy release; upstream main and live documentation may expose incompatible APIs. These are implementation references, not a claim that their exact APIs have been verified against the current repository.

- [Bevy examples](https://bevy.org/examples/) — locate version-appropriate rendering and diagnostics examples.
- [Bevy source examples](https://github.com/bevyengine/bevy/tree/main/examples) — compute shaders (Game of Life), storage buffers, custom instancing, indirect rendering and GPU readback.
- [Bevy Pixel Grid Snap](https://bevy.org/examples/2d-rendering/pixel-grid-snap/) — logical-resolution presentation.
- [Bevy Hanabi](https://github.com/djeedai/bevy_hanabi) — GPU particle lifecycle, effect modifiers and rendering integration reference.
- [wgpu documentation](https://docs.rs/wgpu/) — buffer usages, device features, limits, compute and indirect drawing.
- [WGSL specification](https://www.w3.org/TR/WGSL/) — storage layout, atomics, synchronization and shader semantics.
- [Curl-Noise for Procedural Fluid Flow](https://www.cs.ubc.ca/~rbridson/docs/bridson-siggraph2007-curlnoise.pdf) — procedural divergence-free velocity fields.

