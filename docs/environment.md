# Minicraft Rust Edition — Environmental rendering implementation plan

**Target experience** — Hold the camera still on a shoreline. A gust moves through the trees, cloud shadows cross the beach, sunlight disappears, and the first drops disturb the lake. After the shower, damp sand and shallow pools catch the returning light. By night, the shoreline remains readable around isolated points of warm light.

This is an implementation specification for a Rust and Bevy 2D tech demo. It assumes the reported terrain, water, day cycle, shadows and ongoing particle work. Verify capabilities against the locked Bevy version and actual render captures. All numeric defaults below are tuning proposals, not benchmark results. Each phase ends with a visual or measurable acceptance test.

## Delivery priorities

See [implementation results, visual comparisons and measurements](benchmark/environment.md)
for E3–E11. The renderer uses shared moisture profiles, per-surface mist and a
bounded light list. The optional scattering and indirect-light experiments
remain disabled by default. The checklist below describes the original
proposals; alternative implementations and validation limits are recorded
in the results.

### Delivered and verified

- [x] E3–E4: directional sprite shading, contact, HDR, grading and selective bloom.
- [x] E5–E7: shared weather, wind, rain collisions, water impacts, wetness and temporary pools.
- [x] E8: height-aware mist and optional four-slice scattering.
- [x] E9: lanterns, fireflies, local shadowing and independent emission controls.
- [x] E10: optional cached indirect light, blocker fixtures and GPU reference comparison.
- [x] E11: inspector, capture automation and three-run shore and storm baselines at both output sizes.

The optional effects received one timing pass each. Live testing on a device
without compute support remains open.

| Milestone | Work | Evidence required before moving on |
|---|---|---|
| A · Ground the scene | E0–E2 | Distinct terrain regions, convincing object contact and stable shadow projections |
| B · Establish light and color | E3–E4 | Readable day, dusk and night using identical framing |
| C · Make weather spatial | E5–E7 | A storm remains recognizable with rain streaks hidden |
| D · Add atmospheric depth | E8–E9 | Fog, local lights and optional scattering preserve small silhouettes |
| E · Assess experiments | E10–E11 | Side-by-side captures and measured cost justify each enabled effect |

Use independent E numbers so Particle Phase 8 continues to mean GPU collision and secondary effects. Begin E0 during that work. Carry Particle Phase 9 instrumentation into every milestone. Finish A–C before deciding how much experimental rendering to keep.

## E0 — Reproduce the problems and establish the render contract

See [E0 capture protocol and evidence](environment-e0.md) for replay commands, camera positions, pass inventory and remaining limitations.

- [x] Record the actual Bevy and wgpu versions, enabled features, adapter, backend, texture format capabilities, camera order, render layers, HDR state, MSAA, target dimensions, exposure, bloom, grading and final display conversion. Trace one frame from terrain to UI. Mark each proposed pass as present, missing or experimental.
- [x] Save the shoreline view with the isolated cactus, open grass, trees and lake. Add a dense canopy view, a chunk corner at negative coordinates and a dark clearing with a movable test light. Record seed, world origin, camera, zoom, clock tick, weather history and particle seed. Replay from a known reset for stateful effects.
- [x] Capture the current renderer with all effects enabled and each suspect effect disabled. Save logical-resolution color before presentation alongside the displayed image. Inspect shadow and rain masks separately.
- [x] Define one world-to-logical-pixel transform. Document axis signs, tile width in logical pixels, texel-center convention and sprite pivots. Use Euclidean division for signed chunk coordinates. Keep simulation continuous and snap only the final raster position. Use camera-relative float coordinates for rendering large worlds and integer global cells for procedural seeds.
- [x] Preserve the existing eight-frame water atlas, shared clock, depth data, shoreline cutouts and reflection path where available. Confirm that particle wind, surface queries, impact queues and light sampling actually exist before wiring consumers.

### Shared inputs and ownership

| Input | Update rule | Consumers |
|---|---|---|
| Terrain material, elevation, water coverage and depth | Generate with chunk, patch edited cells | Ground, rain, wetness, water |
| Ground occupancy, canopy height, sprite coverage and receiver height | Rebuild affected bounds on object changes | Contact, projected shadows, impacts, local visibility |
| Solar and lunar directions, linear radiance, ambient tint | Sample once per simulation tick, interpolate for presentation | All lit draws, sky reflection, fog |
| Wind, cloud transmittance, precipitation, humidity | Evaluate from the same weather timeline and world field | Vegetation, particles, water, lighting |
| Surface moisture, pooled water and ripple disturbance | Separate persistent fields with distinct decay | Ground shading and reflections |
| Color processing and diagnostics | Per world view | HDR composition, presentation, F3 comparison |

Extract a coherent frame snapshot into Bevy's render world. Keep large chunk and simulation buffers resident. Send changed ranges and small view uniforms. Use GPU-compatible layout derivation or explicit alignment and test Rust/WGSL offsets. Treat IDs as integers with exact loads, scalar fields as linear data and albedo as sRGB input decoded once. Never filter material IDs across a shoreline.

**Gate** — Pause every clock, including wind, particle interpolation, water frames and temporal noise. Pan 53 logical pixels across a chunk boundary. After alignment, compare the common interior excluding newly visible edges and filter support. Require zero differing pixels for deterministic unfiltered world layers. Measure filtered and temporal layers separately.

## E1 — Break terrain repetition without hiding the pixel art

Reference pairs: [clearing, grove and shoreline](environment-e1.png), top to bottom.
Left: terrain albedo at noon. Right: lit at 18:00. Use `--features debug-tools
-- --e0 shore dusk` with `cargo run --locked`, substituting `clearing` or
`canopy` and `neutral` for the other captures. Both signed E0 pans matched
exactly without particles or bloom. At [thumbnail size](environment-e1-thumbnail.png)
the clearing has a continuous pale green center, the grove has many dark
clusters and the lake breaks up the shore. A 40×14 reduction of each noon
crop had 15, 46 and 16 dark samples respectively (RGB sum below 285,
excluding blue-dominant pixels); the shore had 150 blue-dominant samples
versus zero and one inland.

The generator caches signed moisture, patch and variation samples (48, 12 and
3 tiles) plus a ranked candidate in four bytes per cell, including the halo.
The worker packs tone, grass mask and detail into the spare blue byte of all
four quadrants. The original two grass shades remain distinct. The neutral
capture shows dry/neutral/moist base RGB of 98/167/95, 96/165/96 and 94/162/97.
Plant art, collision and the existing grove field stay unchanged. Five 8×8
detail layers share the terrain atlas. Packed tile records select their layer,
offset and global rank. All opaque pixels fit inside the owner tile, so the
existing chunk draw and bounds cover every instance without a second draw.
`-` zooms out, `=` zooms in and `0` restores automatic integer scale.
Zoom-out reduces the rank cutoff from 44 to 22. F6 → Ground detail density
scales the cutoff without regenerating terrain. Compare `neutral` and
`overview` against the same `bare` capture to isolate decorations.
`--e0 clearing overview` retained 99 of 163 changed pixels at the same coordinates;
grove retained 120/192 and shore 103/162, with zero new positions in all three
aligned 480×270 crops. The overview allows half-scale presentation on small
windows; larger windows retain integer scaling.

- [x] Evaluate seeded world-space fields at three scales. Start with wavelengths of 32–64 tiles for moisture, 8–16 for vegetation patches and 1–4 for local variants. Give each field an independent seed. Cache slow fields during chunk generation and use world coordinates for border samples.
- [x] Build a small palette ramp for each material. Start with dry, neutral and moist grass. Use moisture and shore distance to select a ramp, then preserve each source pixel's shade index. For true-color sprites, try a bounded linear tint first. Compare ±5% luminance against the original. Keep black outlines and small flower highlights stable.
- [x] Reduce the regular grass dot pattern by varying the detail mask itself. Prepare sparse, medium and dense variants with matching edge colors. Changing hue alone leaves repeated dots visible. Avoid rotating sprites with baked directional light.
- [x] Place detail in clusters. Generate one jittered candidate per global cell, assign a stable priority and reject candidates within a material-specific radius of a higher-priority neighbor. Enumerate a border at least as wide as the exclusion radius. Only the owner chunk emits the winner. Break ties by cell coordinates.
- [x] Weight tree density by a broad grove field and clearings by its complement. Bias fallen leaves toward canopies, reeds toward suitable banks, pebbles toward rock and sparse debris toward sand. Keep props outside blocked footprints. Separate decorative density changes from gameplay collision changes.
- [x] Instance small decorations by atlas and drawing layer. Cull by expanded chunk bounds. On zoom-out, thin by stable candidate rank so surviving details retain their positions.

### Asset reuse and procedural variation strategy

Prioritize the existing sprite atlas and procedural generation
techniques before introducing new artistic assets.

The initial implementation should demonstrate how much visual
diversity can be achieved using the existing artwork, GPU shaders,
deterministic transformations and procedural detail generation.

New manually authored sprites are not required for this phase.

**Atlas audit.** Each 16×16 interior has 246 base and ten accent pixels:
grass `#60a560/#8ed38e`, sand `#e2e26f/#b7b75b`, dirt `#816953/#533b25`,
rock `#c2c2c2/#949494`. Water repeats the pattern across eight blue frames.
Only plain grass and sand surrounded on four sides by the same material
use all eight square symmetries. The global cell hash includes seed and
material. Its low bits transform quadrant addresses and UVs together; high
bits perturb palette thresholds alongside elevation and moisture. Preserve
authored transitions, rock relief, submerged dirt, water animation and plant
silhouettes. Use fern and oak foliage, trunk, rock, dirt and sand swatches
for procedural details. The current regions read distinctly with those
assets; defer additional artwork until a specific missing silhouette appears.

- [x] **Inspect the existing sprite atlas.** Identify reusable
  terrain textures, decorative elements, palette ranges and
  sprites suitable for rotation, mirroring and recoloring.
  Preserve sprites containing directional lighting or
  orientation-dependent features.

- [x] **Implement procedural material variation.** Combine
  existing albedo textures with multi-scale world-space
  fields controlling hue, saturation and luminance.
  Reuse existing elevation and moisture data when available.

- [x] **Implement deterministic tile transformations.** Use
  a stable hash derived from the world seed, global tile
  coordinates and material identity to select compatible
  rotations, reflections and palette variants.

- [x] **Generate procedural detail masks.** Create sparse,
  medium and dense variations of terrain details using
  deterministic pixel masks. Preserve the source material's
  palette and logical pixel resolution. Avoid introducing
  uncorrelated noise across the entire terrain.

- [x] **Experiment with procedural sprite generation.**
  Generate small decorative elements such as pebbles,
  grass tufts, fallen leaves and ground debris using
  pixel masks, geometric rules and existing palette colors.

- [x] **Evaluate a generated detail atlas.** For reusable
  procedural shapes, generate a compact texture atlas
  during asset initialization. Compare this approach
  against direct fragment shader evaluation. Avoid
  regenerating static decorative textures every frame.

  A temporary fragment implementation evaluated the same stem and fleck
  masks, selected sRGB swatches and decoded them directly. All three seed-42
  `neutral` captures matched the atlas exactly (ImageMagick `compare -metric AE`,
  zero differences per 942×1030 logical image). Keep the atlas: five RGBA8
  layers cost 1,280 bytes plus 1,280 bytes of matching relief allocation.
  A single exact load replaces the shape branches and palette conversion.
  This comparison establishes visual equivalence; GPU time was not measured.

- [x] **Separate base terrain from decorative details.**
  Preserve terrain classification, collision data and
  original artwork. Render cosmetic variations independently
  so their density can be adjusted without modifying
  gameplay-related world data.

- [x] **Preserve spatial and temporal consistency.**
  All procedural variations must remain stable across
  camera movement, chunk regeneration and chunk boundaries.

- [x] **Evaluate the need for additional artwork only after
  the procedural baseline is complete.** Introduce new
  manually authored sprites only when the existing assets
  and procedural techniques cannot provide the required
  visual diversity.

**Gate** — At normal zoom, identify a clearing, a grove and a shoreline by texture alone. At thumbnail size, large regions should read before individual details. Generate adjacent chunks in reversed order and compare sorted placement IDs. Verify the same terrain under neutral light and at dusk.

## E2 — Correct object grounding, projected shadows and occlusion

[Shoreline diagnostics at 4×](environment-e2.png), left to right by row:
lit and anchor overlay; height weights and ground receivers; contact and
proximity; solar visibility without either ambient term and overcast without
contact. Reproduce with `cargo run --locked --features debug-tools -- --e0
shore anchors`, replacing `anchors` with `full`, `weights`, `receivers`,
`contact-mask`, `ao-mask`, `projection` or `overcast`. F6 exposes the same
shadow diagnostics. Cyan marks bounds, yellow the support, red the pivot
and green the projection. The center cactus has zero weight on its last
opaque row and projection coverage on that row and the next sand pixel.

Run `cargo test --locked --features debug-tools offscreen_shadow -- --ignored`
on Vulkan. At the same negative tile the test checks cactus, oak, birch and
isolated rock with both ambient masks off: 360 one-degree samples at five
elevations, repeated with a shifted view and 35% light weight (14,400 samples).
It checks the support pixel and, for upright shadows through 60°, two pixels
on either side along the light axis. The attenuation run isolates geometry;
the overcast capture exercises the actual cloud field. The frozen E0 pans
check the composite across signed chunk boundaries.

### E2.1 · Diagnose the cactus first

- [x] Render an overlay of sprite bounds, atlas trim offset, opaque base pixels, world pivot, projected base, height weights and receiver mask. Compare an isolated cactus, a rock and two tree variants at the same coordinates. Inspect vertical UV inversion, atlas padding, flips and mismatched pixel units.
- [x] Author a ground anchor in untrimmed source pixels for each variant. Transform it with the same trim, scale and flip operations as the visible sprite. Derive the caster from the final world anchor. Keep the cactus base at height zero even when its source rectangle contains transparent rows.
- [x] Draw a compact contact mask beneath the opaque footprint, starting with 1–2 logical pixels of falloff. Keep it visible under overcast ambient light. A contact mask must never conceal a detached projection during testing.

### E2.2 · Project a silhouette with bounded length

Use a coordinate system with positive height above ground. Let L point from the receiver toward the light. Express height and horizontal displacement in compatible world units. For a simple upright cutout, map source rows to height and source columns to an authored ground axis. A top-down canopy may need a separate ground footprint and height profile.

```text
horizontal = length(L.xy)
direction  = -L.xy / max(horizontal, epsilon)
slope      = horizontal / max(L.z, 0.05)
length     = cap * tanh(object_height * slope / cap)
projected  = ground_anchor + footprint_offset + direction * length * height_weight
visibility = smoothstep(0.02, 0.15, L.z) * cloud_transmittance
```

- [x] Use a positive cap per caster. Start near 1.25 sprite heights for cacti and 1.75 for trees. Evaluate the smooth cap on CPU per profile when convenient. Skip projection below the horizon. At zenith the directional displacement approaches zero.
- [x] Set height weight to zero on the support pixels. A cactus uses a narrow base and distinct arms. A tree uses a grounded trunk and broader canopy. A rock uses a shallow dome. Avoid adding the original vertical sprite offset a second time.
- [x] Rasterize connected strips or a small grid with interpolated atlas UVs and alpha cutoff. Split discontinuities between trunk and canopy if necessary. Inspect edge-on collapse when the light aligns with the footprint axis. Use a finite footprint or crossed cutouts for that case. Avoid forward scattering individual source texels.
- [x] Combine overlapping opacity masks with max coverage where supported, or an equivalent bounded union. Apply the resulting visibility once to direct light. Keep separate masks for independent light directions. Treat the existing hardware box approximation as a debug comparison.
- [x] Include offscreen casters up to the maximum projected reach. Use receiver masks to prevent shadows crossing elevated walls incorrectly. If water receives shadows, attenuate its direct reflection term consistently with the light model.

### E2.3 · Ambient occlusion

- [x] Bake a small proximity term from ground occupancy and relative height. Sample 8 directions at 1, 2 and 4 logical pixels as a starting point. Weight near obstacles more heavily. Allocate a halo covering the largest tap, independent of the water texture's one-tile halo.
- [x] Apply a capped reduction to ambient illumination only. Combine contact and proximity using the stronger occlusion initially. Recompute changed bounds expanded by the kernel radius, including neighboring chunks.

The RG8 mask atlas stores silhouette and proximity in seven 24×24 layers.
Each profile uses a four-pixel apron. Redrawing instance bounds across chunk
edges replaces a separate per-chunk AO cache. Overlapping profiles use max
coverage with contact, capped at 35% ambient loss. This approximates joint
occlusion by the strongest caster. The sun and moon use independent channels.

**Gate** — Sweep azimuth through 360° at elevations of 3°, 10°, 30°, 60° and 89°. With contact disabled, the projected base must meet the support within one logical pixel whenever visible. Verify no direction flips, detached rectangles, seam clipping or abrupt length changes. Repeat under cloud cover and with the camera moving.

## E3 — Light sprites and ground consistently

- [ ] Prototype a cactus, a tree and a rock. Pair albedo with a linear normal texture, a height profile and material/emission masks. Generate an initial normal from smoothed height differences, then correct canopy, trunk and arm boundaries by hand. Keep projection height independent from fine surface relief.
- [ ] Dilate valid normal values into transparent padding. Decode normals in linear space, handle mirrored axes and verify green-channel orientation using a rotating test light. Use a neutral normal for missing assets. Reduce baked directional highlights that fight moving light.
- [ ] Compare continuous diffuse shading with four discrete levels. Apply quantization to diffuse response, leaving ambient and emission independently adjustable. Use a smooth transition near thresholds if a slow sun sweep produces distracting flashes.
- [ ] Compute illumination once per surface. If the current renderer already multiplies the final image by daylight, migrate that contribution before enabling per-material lighting.

```text
direct = sun_rgb * sun_visibility * cloud_T * diffuse(N, sun_dir)
       + moon_rgb * moon_visibility * diffuse(N, moon_dir)
indirect = ambient_rgb * (1 - local_occlusion) + optional_bounce
scene_linear = albedo_linear * (direct + indirect + local_diffuse)
             + reflected_specular + emission
```

Define visibility here as geometric and horizon visibility only. If the shadow pass already includes cloud attenuation, remove the second factor. Apply cloud cover to lunar light as appropriate. Use the same incident radiance for water highlights and air particles.

**Gate** — Move the sun from left to right. The lit cactus edge must switch sides, the trunk must stay grounded and the unlit side must retain detail. Check that disabling emission leaves diffuse shading unchanged.

## E4 — Establish HDR, grading and selective bloom

### E4.1 · Verify the view pipeline

- [ ] Trace which camera renders into the virtual canvas and which presents it. Enable HDR on the view that produces bright world pixels. Verify a floating-point target such as RGBA16Float where supported. Inspect values above 1.0 before tone mapping with a test strip of linear intensities 0.18, 0.5, 1, 2, 4 and 8.
- [ ] Keep albedo decoding, lighting, additive emission, atmospheric composition and bloom in linear space. Perform one tone mapping operation, followed by the appropriate display encoding. Confirm the actual placement of Bevy grading controls in the selected tonemapper. Keep the presentation camera neutral and egui outside world effects.
- [ ] Start with an integer-scaled logical canvas, point sampling for artwork and no temporal jitter on sprite edges. For noninteger windows, test letterboxing. Filter only separate low-frequency light or fog buffers. Never blur the base color to upscale an atmospheric pass.
- [ ] For custom fullscreen work, use the locked version's 2D view scheduling mechanism. Check readiness of pipelines and bindings before requesting a source/destination swap. Bind the current source each invocation, write every destination pixel and avoid sampling the active attachment. Rebuild size-dependent resources after resize. Filter out UI and auxiliary views.

### E4.2 · Choose a grade using reference scenes

| State | Direct light | Ambient and shadows | Reference detail |
|---|---|---|---|
| Dawn | Low warm light | Muted violet | Long soft tree shadows |
| Noon | Slightly warm neutral | Cool open shade | Sand retains texture |
| Dusk | Amber and directional | Purple-blue | Narrow gold reflection on water |
| Clear night | Weak cool moon | Blue-green separation | Shore, trunk and grass remain distinct |
| Storm | Diffuse, low contrast | Cool gray | Wet ground reads darker than dry ground |

- [ ] Calibrate neutral noon first. Compare available tonemappers on identical HDR captures. Pick the one preserving the grass ramp, pale sand and small emissive highlights. Lock exposure during comparisons. Keep auto exposure off until a full day cycle works.
- [ ] Interpolate keyframes by solar elevation and distinguish rising from setting. Blend exposure in stops and lighting in linear RGB. Blend the weather override separately. Avoid compensating for darkness with a second full-screen night tint.
- [ ] Begin with native grading controls. If richer palette control is needed, compare a 16³ or 32³ LUT against an identity LUT. Define its input domain explicitly. For a display-referred LUT, sample after tone mapping in its authored encoding and convert back as required by the output target. Sample texel centers and blend LUT outputs continuously.
- [ ] For optional palette reduction, test a small ordered dither anchored to world pixels before quantization. Disable it if it reinforces the regular grass pattern or crawls across the camera.

### E4.3 · Constrain bloom

- [ ] Start with native 2D bloom and an HDR threshold above ordinary diffuse surfaces. Test sand at noon, foam, moon glints, fireflies and a lantern. Brightness thresholding alone cannot guarantee material selection.
- [ ] If sand blooms alongside emitters, render a separate emission/glint mask, downsample and blur only that contribution, then add the halo to HDR color before tone mapping. Preserve the original sharp core. Disable overlapping native bloom for this path.
- [ ] Tune radius in logical pixels. Start with 1–3 pixels for fireflies. Clamp reflection spikes before bloom extraction if isolated glints flicker. Compare a logical-resolution halo with a smoother independent buffer.

**Gate** — Capture five lighting states with fixed framing. Night must retain at least three distinguishable material regions. Disable bloom and confirm all gameplay silhouettes remain readable. Solid UI color swatches must be identical across grades. An identity custom pass should match the bypass within one 8-bit code value after output conversion.

## E5 — Share wind and weather across the scene

- [ ] Extend the wind sampling introduced in Particle Phase 3. Define horizontal velocity in logical pixels per simulation second. Keep cloud travel, surface waves, leaf drag and falling rain as distinct responses to that field. Use an integrated travel offset so changing wind speed never jumps the noise phase.
- [ ] Introduce slowly varying gusts sampled at world positions. Start with a wavelength of 12–30 tiles. Sample trees at the base, with a small stable phase offset per plant. Allow a gust to travel across the frame visibly. Use the same displacement function for the visible canopy and its shadow.
- [ ] Deform a subdivided sprite strip using top weight squared. Keep the support row stationary. Start with 1–2 logical pixels of crown motion and zero displacement for rigid cacti and rocks. Compare snapped vertices against discrete authored sway frames. Reject any variant that tears the outline or moves the trunk.
- [ ] Drive cloud coverage, optical thickness, rain rate, humidity and wind from independent curves. Expose both target and current values. For smooth convergence use the following update with positive time constant tau.

```text
current += (target - current) * (1 - exp(-dt / tau))
cloud_T = exp(-optical_depth)
local_rain = storm_rate * smoothstep(low, high, local_cloud_density)
```

Avoid coupling precipitation to a single binary cloud threshold. Let a broad storm field sustain rain while smaller clouds modulate local intensity. When practical, advect the expected impact footprint downwind by drop flight time. Reuse existing cloud-shadow coordinates and distinguish overhead density from the sun-projected shadow location.

### Repeatable 90-second storm

| Time | Weather action | Expected image |
|---|---|---|
| 0–10 s | Clear baseline | Warm sand, sharp direct shadows |
| 10–25 s | Increase wind and coverage from 0.2 to 0.85 | Moving shade crosses trees and water |
| 25–35 s | Raise optical depth, begin sparse drops | Direct sun fades, highlights weaken |
| 35–55 s | Sustain rain, coverage near 0.95 | Impacts, wet sand, disturbed reflection |
| 55–65 s | Reduce precipitation to zero | Drips and ripples outlast streaks |
| 65–90 s | Open clouds gradually | Returning sunlight catches remaining moisture |

Run once with the sun frozen and again through dusk. Keep weather time independent of an accelerated astronomical clock. Record the exact curves for repeatable comparisons.

**Gate** — Hide rain sprites and show the 10 s, 45 s and 75 s frames in random order. A reviewer should be able to distinguish clear, storm and recovery from light, surfaces and water alone.

## E6 — Anchor rain to the world

### Connect Particle Phase 8

- [ ] Reuse the existing GPU surface query and secondary event path. Model a drop as a world ground position, height above a common datum and velocity. Project height through the same convention used for elevated sprites. Retain previous and current state for swept impact detection.
- [ ] For a segment with constant receiver height H, solve the crossing fraction as shown below. Check the segment against crossed material cells for fast lateral motion. Use a bounded grid traversal or substeps near height discontinuities.

```text
if z0 > H and z1 <= H:
    t = clamp((z0 - H) / max(z0 - z1, epsilon), 0, 1)
    hit_xy = mix(xy0, xy1, t)
```

- [ ] Test canopy coverage at the candidate hit, including transparent gaps. Resolve the earliest valid surface along the segment. Terminate each drop once, clip streaks at the hit and enqueue one impact with position, surface ID, energy, tick and stable seed. A delayed drip can generate a separate event.
- [ ] Split visible rain by depth relative to opaque objects. Clip behind-canopy streak fragments using coverage and height where available. Keep a sparse foreground band. Avoid one full-screen blend with equal streak lengths and brightness. Vary length by projected velocity and an art-directed shutter time independent of frame duration.
- [ ] Expand upstream spawn bounds by wind displacement over maximum flight time plus camera movement margin. Populate newly visible cells from deterministic world seeds and staggered ages. Avoid a dry strip after panning or a full-screen burst after teleportation.

| Receiver | Immediate event | Persistent response |
|---|---|---|
| Open water | Small broken ring | Short normal disturbance |
| Grass | Low contrast, 1–2 pixel fleck | Slow darkening |
| Sand | Brief dark mark | Broader wet patch |
| Stone | Brighter, short lateral splash | Narrow reflected highlight |
| Canopy | Leaf-level flicker | Occasional delayed drip near an edge |

### Keep collision costs bounded

- [ ] Use a fixed-capacity GPU event buffer. Track attempted, accepted and dropped events. Clamp indirect work to capacity. For overflow, thin cosmetic candidates by stable hash before enqueueing. Keep rainfall accumulation independent of event loss.
- [ ] For water, reuse existing ripple bins or splat impulses into a bounded field. If propagation is needed, compare instanced ring quads against a damped wave stencil. For a square grid with a five-point Laplacian, keep wave speed times fixed step divided by cell spacing below 1/√2. Exchange border values at each substep or use a continuous world-aligned window.
- [ ] Combine disturbance gradients with the existing water normal before evaluating highlights and reflections. Mask shoreline samples with water coverage. Avoid running a second reflection trace per drop. Under heavy rain, increase roughness and attenuate sharp glints while preserving depth shading.

**Gate** — Freeze a drop immediately before and after crossing a canopy, shore and chunk edge. Verify one receiver per drop, no splash below an intercepted drop and no ring on dry sand. Compare 30, 60 and 120 FPS at equal simulation ticks. Check camera pans with wind in both directions.

## E7 — Model wetness and temporary pools

- [ ] Keep surface moisture separate from standing water. Begin with one moisture value per tile and a higher-resolution deterministic breakup mask. Upgrade to 2–4 samples per tile only where captures show blocking. Use an unfiltered material mask at edges.
- [ ] Integrate moisture at a fixed 5–10 Hz initially. Let R be normalized rain rate, C canopy interception, A material absorption, E drying rate and W moisture in [0,1]. Use coefficients in inverse seconds. This closed form is stable for constant inputs over a step.

```text
a = A * R * (1 - C)
b = E * (1 - humidity) * (1 + sun_factor + wind_factor)
k = a + b
if k > epsilon:
    W = a / k + (W - a / k) * exp(-k * dt)
```

- [ ] Start with faster visible darkening on sand than grass. Test linear albedo multipliers of 0.75–0.9 at full wetness. Reduce roughness selectively on rock and compact soil. Avoid metallic grass and broad white reflections.
- [ ] Derive depression capacity from local elevation relative to surrounding samples. Reject permanent water, steep slopes and blocked cells. Accumulate excess rain after saturation, cap by capacity and subtract drainage and evaporation. Use a stable noisy edge and hysteresis so tiny pools do not flicker.
- [ ] Reuse sky tint and reflected light direction for shallow pools. Start with an inexpensive sky approximation. Reuse the existing reflection result only if valid at the pool's position. Benchmark sparse ray queries separately.
- [ ] Store wetness and last simulation tick for recently unloaded chunks. On reload, integrate missed weather intervals from a bounded history or approximate long absences using regional moisture. Never reset a newly visible chunk to dry during a storm. Keep transient ripple history separate.

**Gate** — Compare the same beach before rain, during rain and 20 seconds after clearing. Change particle quality while holding weather fixed. Wet coverage should remain unchanged. Unload and reload a wet chunk next to a resident one and check for discontinuities.

## E8 — Add atmosphere with explicit height information

### Ground mist

- [ ] Start with an analytic layer using shoreline distance, humidity, time of day, wind and local height. Use a slowly advected world field. Maintain a minimum patch size of several tiles to avoid smoke-like noise.
- [ ] Estimate the path through a shallow fog slab above each visible receiver. A top-down orthographic camera has little conventional distance variation. Derive path length from receiver height and fog ceiling. Where only sprite layers exist, composite ground fog before elevated canopies.
- [ ] Compute transmittance T = exp(-density × path_length). Composite in linear HDR as scene × T + fog_radiance × (1 − T). Use the current ambient sky and light visibility for fog color. Avoid attenuating emission twice.
- [ ] Render low-frequency fog at half logical dimensions initially. Upsample using receiver height or coverage near edges. Keep the UI and opaque canopy cores clean. Check intermediate alpha if the canvas is transparent.

### Optional 2.5D light scattering

- [ ] Proceed only after mist and visibility masks are stable. March 4–8 samples through the shallow slab along the view ray. At each height, query visibility toward the sun using a height-aware shadow representation. A ground shadow texture alone cannot recover visibility above a canopy.
- [ ] For a low-cost approximation, reconstruct a small set of height-slice visibility masks from caster profiles. Interpolate between slices and multiply by cloud transmittance once. Compare with a short light-direction height-field march on a small test area.
- [ ] For each segment accumulate T × (1 − exp(−sigma_t × ds)) × scattering_albedo × incident_light × phase. Then update T by segment transmittance. Use this integration in place of analytic fog for the same volume. Skip the pass when density or direct sunlight is negligible.
- [ ] Keep temporal accumulation disabled initially. If needed, reproject in world coordinates and reject history on camera cuts, disocclusion, abrupt lighting changes or chunk replacement. Favor static world-space sampling over animated noise.

**Gate** — At noon in clear air the effect should be nearly invisible. At humid dawn, shafts must respond to moving occluders and disappear with direct light. If the view reads as a screen-space radial blur, keep analytic mist and disable scattering.

## E9 — Establish a nighttime focal point

- [ ] Place a temporary lantern near a tree and a rock. Add a small group of fireflies near water. Separate visible emissive pixels, illumination of neighbors and optical bloom. Each must have an independent F3 toggle.
- [ ] Cull lights by world-space influence bounds. Start with a low-resolution RGB light buffer for broad illumination. For normal-mapped sprites, retain incident direction through a short per-tile light list or evaluate the strongest lights per fragment. A scalar brightness buffer loses direction.
- [ ] Use smooth finite falloff, for example max(0, 1 − (d/r)²)². Include relative height in light direction. Sort candidates by estimated contribution with a stable ID tie-break. Limit shadows to the strongest few lights and fade transitions near the selection boundary.
- [ ] Query occupancy or height for local visibility. Compare a short bounded march with a cached visibility mask for static lights. Batch firefly emission and promote only a limited subset to actual lights. Preserve a dark region around each lit area to maintain contrast.
- [ ] Pass local radiance to wet stone and water where meaningful. Avoid sampling already tone-mapped screen color as incident light.

**Gate** — Move the lantern behind a rock with bloom disabled. The nearby ground must brighten, the blocked region must darken and the sprite's lit side must follow the source. With bloom enabled, the lantern core must remain sharp.

## E10 — Optional indirect illumination experiment

Treat this as a separate comparison after direct lighting works. Check whether the existing renderer already evaluates indirect light. Keep an inexpensive ambient fallback.

- [ ] Build a small world-aligned test field containing an emissive patch, opaque wall, doorway, colored ground and thin cactus. Capture emission, reflectance and occupancy separately. Define whether canopy pixels transmit, block or belong to a second height layer.
- [ ] Compare the baseline with a 2D radiance cascade prototype. Start with dense near probes and sparse angular sampling. Double probe spacing and increase angular resolution at successive distances. Use contiguous distance intervals and record the actual probe, direction and texel cost per cascade.
- [ ] Store radiance and transmittance per interval. Merge far into near using L = L_near + T_near × L_far and T = T_near × T_far. Validate against a brute-force directional reference on a small static field. Inspect leakage at thin walls and probe interpolation boundaries.
- [ ] Distinguish propagation of direct emission from diffuse bounce. For a single bounce, derive secondary outgoing radiance from irradiance on lit surfaces and bounded diffuse reflectance. Exclude direct contributions already accumulated by E3 and E9. Start without temporal feedback.
- [ ] Test a moving lantern, chunk replacement and a sudden night-to-day transition. Track ghosting, memory and dispatch cost. Keep the experiment disabled by default unless it improves the same captures at the agreed budget.

**Gate** — The wall blocks direct light, the doorway transmits it and a colored surface affects nearby indirect light without runaway brightness. Document where the 2D approximation fails for elevated objects.

## E11 — Instrumentation, budgets and final review

### F3 tools, debug builds only

- [ ] Provide independent toggles for material variation, details, contact, projection, occlusion, normals, direct and ambient light, wind, cloud transmission, streaks, impacts, moisture, pools, fog, scattering, local lights, indirect light, grading and bloom.
- [ ] Visualize anchor and projected base, receiver ID, height, normals, wetness, ripple gradients, cloud transmittance, HDR luminance, bloom extraction and clipping. Support pause, single tick, storm replay and fixed solar position.
- [ ] For grading comparisons, split one frozen HDR input across two outputs. For geometry or simulation changes, replay from identical state and compare captures. Keep dual rendering out of performance runs.
- [ ] Report visible chunks, instances, impact overflow, active lights, GPU buffer bytes, texture dimensions, CPU preparation time and GPU pass timings. Use timestamp queries when supported. Mark unavailable values explicitly. Use delayed asynchronous readback for diagnostics.

### Proposed performance experiment

Target a 16.67 ms whole-frame budget at 60 Hz on the selected reference machine. Measure the existing renderer first. Start with a provisional **3 ms incremental GPU budget** for A–D at the recorded logical resolution. Revise it against actual headroom. Reserve independent measurements for hardware water reflections and E10.

| Incremental work | Initial target | First quality reduction |
|---|---:|---|
| Terrain details, normals, shadows | 0.8 ms | Reduce decoration density and cached mask refresh |
| Wind, weather, wetness, impacts | 0.5 ms | Reduce cosmetic splash count and wetness update rate |
| HDR composition, grading, bloom | 0.6 ms | Reduce halo buffer dimensions and filter taps |
| Fog and scattering | 0.7 ms | Disable scattering, retain analytic fog |
| Local lights | 0.4 ms | Reduce shadowed lights and light-buffer resolution |

- [ ] Benchmark release builds after pipeline compilation and 10 seconds of warm-up. Run each fixed 90-second sequence three times. Record median, p95 and p99 CPU and GPU times separately. Compare full-frame deltas with one effect changed. Do not add overlapping CPU and GPU durations.
- [ ] Record adapter, backend, driver, output and logical resolutions, scale, synchronization mode, weather, visible area and reflection mode. Compare 1080p and 4K presentation with the same logical scene to isolate presentation-resolution costs.
- [ ] Calculate memory as width × height × bytes per texel × layers × samples, including ping-pong targets and mip levels. Two 640 × 360 RGBA16Float targets consume about 3.52 MiB before mips. Two at 3840 × 2160 consume about 126.56 MiB. Keep full-output allocations intentional.
- [ ] Check missing compute or texture capabilities, pipeline compilation delays, minimized windows, resize, teleportation and rapid toggles. Preserve neutral fallback textures and a valid world image whenever an optional pass is unavailable.

### Final capture checklist

- [x] Same shoreline at noon, sunset, clear night, storm peak and recovery.
- [x] Cactus shadow sweep with contact off and on, including low solar angles.
- [x] Forest gust, canopy interception, water impacts and damp sand in one shot.
- [x] Storm replay with streaks hidden and effects restored.
- [x] Frozen 53-pixel pan across positive and negative chunk boundaries.
- [x] Night lantern with direct light, bloom and optional bounce isolated.
- [x] Before/after captures at native logical scale and normal display scale, with performance results and any rejected experiments.

**Definition of done** — The weather and time of day are legible without debug labels. The cactus stays grounded. Water, vegetation, particles and lighting respond to the same events. Pixel silhouettes survive presentation. The default settings meet the measured frame budget, and expensive experiments can be disabled independently.

## Implementation references

Use the example source corresponding to the project's locked Bevy release. The 3D examples illustrate controls and artistic comparisons. Verify each feature on the active 2D view before relying on it.

- [Bevy · Pixel Grid Snapping](https://bevy.org/examples/2d-rendering/pixel-grid-snap/) — logical canvas and final presentation.
- [Bevy · 2D Bloom](https://bevy.org/examples/2d-rendering/bloom-2d/) — HDR highlights and bloom tuning.
- [Bevy · Color Grading](https://bevy.org/examples/3d-rendering/color-grading/) — global and tonal controls.
- [Bevy · Tonemapping](https://bevy.org/examples/3d-rendering/tonemapping/) — operator comparisons.
- [Bevy · Custom Post Processing](https://bevy.org/examples/shaders/custom-post-processing/) — view-specific source and destination handling.
- Companion document — PARTICLES_IMPLEMENTATION_PLAN.md, especially Phases 3, 5, 6, 8 and 9.
