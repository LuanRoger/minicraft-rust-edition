# Minicraft Rust Edition — Day/Night and Environmental Lighting Implementation Plan

**Status:** Phases 0–3 complete. Next: Phase 4, sprite lighting and auxiliary maps.
**Prerequisite:** Streamed procedural terrain, pixel-perfect rendering, and the existing water implementation.  
**Next milestone:** Ambient particles, followed by the character controller and interactions.

## 1. Objective

Build a unified, dynamic lighting system for the 2D top-down technical demo. The passage of time should produce a coherent change in the appearance of the entire environment: terrain, surface objects, vegetation, water, shadows, and future emissive particles.

Simulate the sun and moon as directional light sources in a virtual 3D coordinate system while preserving the existing 2D renderer. Add procedural clouds whose shadows move over the world and whose coverage influences the reflected sky. Evaluate hardware ray-traced shadows and real-time 2D global illumination as separate, measurable rendering experiments.

Preserve the current visual quality of the water, especially continuous depth transitions, restrained surface motion, and stability across camera movement and chunk boundaries.

### Visual goals

| Time | Ambient and direct light | Shadows | Water and atmosphere |
| --- | --- | --- | --- |
| Dawn | Cool ambient fill with gradually warming sunlight | Long shadows opposite the rising sun | Subtle warm specular highlights and a brighter horizon |
| Midday | Neutral or slightly warm direct light, clear terrain colors | Shorter and more defined shadows | Bright sky reflections, sunlight-dependent caustics |
| Dusk | Warm orange direct light, cooler ambient fill | Long shadows in the opposite direction to dawn | Warm reflected sky, reduced direct-light contribution |
| Night | Low-intensity, cool ambient light with readable sprites | Subtle lunar shadows when moonlight is enabled | Darker water, cool moonlit highlights and visible local lights |
| Passing clouds | Locally attenuated direct sunlight with residual ambient fill | Soft moving cloud shadows | Reduced solar glints and changing reflected sky coverage |

Transitions must be continuous across all times of day, including midnight. Avoid abrupt palette changes, excessive darkness, strong uniform blue filters, and visually dominant brightness bands.

### Scope boundaries

The milestone includes celestial time, ambient and direct lighting, sprite lighting, cloud shadows, object shadows, water integration, local lights, bloom, and an experimental indirect-lighting solution.

A full weather simulator, rain, seasonal astronomy, physical atmospheric scattering, volumetric cloud simulation, dynamic fluid lighting, and player-controlled light sources can be added later. Test all rendering functionality with the current free camera and a small set of static demonstration objects.

## 2. Bevy integration and existing systems to reuse

Bevy's built-in PBR lighting is designed for its 3D pipeline. Ordinary 2D sprites and tilemaps do not automatically respond to a DirectionalLight or GlobalAmbientLight. Use custom 2D materials and render passes to implement illumination while retaining Bevy's renderer, ECS, asset system, camera system, and GPU resource management.

| Existing capability / Bevy feature | Recommended use |
| --- | --- |
| Existing chunk lifecycle and elevation field | Derive ground normals, caster heights where meaningful, and occluder data; preserve deterministic streaming |
| Existing terrain renderer and texture atlas | Preserve sprite batching, atlas coordinates and terrain composition |
| Existing water material and shared wave normals | Evaluate direct and reflected celestial illumination without introducing a second wave model |
| Existing world-space sampling and logical pixel grid | Anchor cloud, shadow and lighting samples to the same coordinates |
| Existing pre-water render target and reflection pass, if implemented | Integrate illuminated underwater floor and environment reflections into their established order |
| Existing auxiliary reflection geometry, if implemented | Reuse proxy meshes and BLAS/TLAS for shadow queries, with independent ray masks or caster metadata where necessary |
| Bevy Time<Virtual>, ECS resources and system sets | Advance and synchronize the environment state |
| Material2d, AsBindGroup, ShaderType | Supply linear-light parameters and textures to custom 2D materials |
| SpriteMaterial / MaterialExtension2d, if present in the pinned release | Add lighting to existing sprites without replacing their rendering path unnecessarily |
| RenderTarget and RenderLayers | Preserve offscreen world rendering and isolate UI/debug rendering |
| RenderApp, extraction and resource preparation | Upload shared lighting parameters, prepare render resources and schedule GPU passes |
| Compute shaders, storage textures and buffers | Implement shadow fields and cascaded radiance experiments |
| Bloom and Tonemapping | Optional HDR highlight processing before final pixel-perfect presentation |
| Existing F3 / bevy_egui diagnostics | Tune the actual lighting configuration and compare modes |

Inspect the actual project and its pinned Bevy/wgpu versions before selecting API names or scheduling hooks. The official examples linked at the end may use newer APIs than those in the project. Use the existing WGSL/WESL conventions and avoid introducing a separate rendering device.

## 3. Shared lighting contract

Create a single authoritative environment state that all visual systems consume. Game time and visual animation time should remain distinct. A paused world clock freezes celestial movement, but waves and drifting clouds may continue unless their own animation or the entire simulation is paused.

Suggested conceptual responsibilities:

| State | Information |
| --- | --- |
| World clock | Absolute or normalized game time, day count, duration and playback speed |
| Celestial state | Sun and moon directions, elevations, colors and intensities |
| Ambient state | Sky fill, horizon color, night illumination floor and sky reflection parameters |
| Cloud state | Seed or noise offset, coverage, opacity, altitude, wind and accumulated displacement |
| Lighting quality | Enabled effects, shadow resolution, maximum distance, indirect-lighting mode |
| GPU lighting state | A consistent packed snapshot of the above data and any viewport/world coordinate mapping |

The system should evaluate the environment once per frame and extract one consistent snapshot to the render world. Share its uniform buffer or equivalent common bindings between passes where practical. If the existing material system requires copying the values into material uniforms, update shared materials and avoid allocating a unique asset or bind group for each tile.

Use GPU-compatible alignment, explicit units and linear RGB colors. Represent directions and colors as aligned vectors when needed. Verify Rust and shader layouts with Bevy's shader-layout support and the selected backend. Keep feature flags and scheduled updates consistent across terrain, objects, water and reflections.

### Coordinate convention

Use the project's existing world X/Y coordinates for the ground plane and a separate physical height axis. For the mathematical examples in this plan:

- World ground plane: X/Y.
- Physical height: Z.
- Ground normal: (0, 0, 1).
- Light direction: a unit vector pointing from a surface toward the light.
- Object height is independent of Bevy's sprite Z sorting value.

If the existing reflection scene uses another axis convention, define an explicit conversion and reuse it throughout.

### Lighting equation

Use a linear-light Lambert-style starting model for diffuse surfaces. Intensities are relative artistic values until a calibrated lighting model is justified.

```wgsl
// Conceptual shader logic; adapt bindings and types to the project.
let sun_ndotl = max(dot(normal, sun_direction), 0.0);
let moon_ndotl = max(dot(normal, moon_direction), 0.0);

let sun_direct =
    sun_color * sun_intensity * sun_ndotl
    * sun_geometry_visibility * sun_cloud_transmittance;

let moon_direct =
    moon_color * moon_intensity * moon_ndotl
    * moon_geometry_visibility * moon_cloud_transmittance;

let diffuse_light =
    ambient_light + sun_direct + moon_direct
    + local_direct_light + indirect_light;

let lit_color = albedo_linear * diffuse_light + emission;
```

Specular, Fresnel, refraction and reflected environment radiance are evaluated separately by the water material. If a physically motivated BRDF is introduced later, account for its normalization and energy distribution consistently across passes.

A global ambient tint is a baseline lighting approximation. The indirect term must represent transported light from other surfaces if it is presented as global illumination.

## 4. Implementation phases

### Phase 0 — Audit and establish a baseline

See the [Phase 0 audit, test scenes and measurements](benchmark/lighting.md).

- [x] **Inspect the existing rendering pipeline.** Identify how the terrain, surface objects, water, reflection targets and final pixel-perfect camera are currently drawn. Document relevant render ordering and texture formats.
- [x] **Inspect ray-tracing status.** Determine whether the water uses working hardware ray queries, software ray traversal, or another reflection mode. Inspect the existing acceleration structures and geometry format before assuming they can be shared.
- [x] **Inspect available Bevy features.** Identify the pinned Bevy and wgpu versions, relevant adapter features, render scheduling API, storage texture support and HDR configuration.
- [x] **Capture a visual and performance baseline.** Record the current water appearance and camera traversal with a fixed seed and viewport. Measure release-build CPU/GPU frame timings where available.
- [x] **Establish a repeatable test scene.** Include flat ground, trees, rocks, shallow and deep water, narrow shorelines, multiple adjacent chunks and an object just outside the visible camera region.

**Acceptance:** The current rendering path and usable GPU capabilities are understood, and later phases can be compared against a reproducible baseline.

### Phase 1 — World clock and celestial system

The clock starts at noon and advances one day per 600 seconds of unscaled
virtual time by default. F3 → **Lighting · live** can pause it, scrub within
the current day, select presets, and tune both orbits. Seeking pauses the
clock without shifting the day count or the water animation.

The app evaluates the shared `Sky` snapshot in `PostUpdate` after F3 edits
and copies it to the render world during extraction. The analytic linear RGB curves use solar altitude
for twilight and an independent lunar color and intensity curve. Default
noon diffuse light on a flat surface is approximately 1.0. Visual
calibration is recorded in the Phase 2 measurements.

- [x] **Implement one world clock.** Advance normalized time using Bevy's virtual delta time and a configurable day length. A proposed initial cycle lasts 600 real seconds at normal playback speed. Use an accumulated integer day count or equivalent representation if elapsed game days are needed.

  Conceptual progression:

  ```text
  day_fraction += delta_seconds * time_scale / day_duration
  carry whole days into day_count
  day_fraction = day_fraction mod 1
  ```

  Validate positive day duration and finite values. Use an explicit wrap operation that also handles debug scrubbing.

- [x] **Calculate the solar trajectory.** Start with a stylized deterministic orbit that rises near 06:00, reaches maximum elevation at 12:00 and sets near 18:00. Allow the horizontal orientation of the orbit and its maximum elevation to be tuned for the top-down camera.

  A suitable analytical starting point is a vector moving along a tilted great circle. With unit orthogonal horizontal vectors E (east) and N (north), and maximum elevation alpha:

  ```text
  theta = 2*pi*(day_fraction - 0.25)
  M = cos(alpha)*N + sin(alpha)*Z
  direction_to_sun = cos(theta)*E + sin(theta)*M
  solar_elevation = asin(direction_to_sun.z)
  ```

  This produces a normalized vector and predictable direction changes. It is a fictional-world approximation, not a geographic astronomical model.

- [x] **Implement the lunar trajectory.** Start with a separate adjustable phase offset, initially approximately 12 game hours. Use an independent intensity and color curve. A fixed representative moon phase is sufficient; realistic lunar phases can be a later experiment.
- [x] **Define horizon visibility and twilight.** Fade direct sunlight to zero near/below the horizon, while maintaining a smoothly changing ambient sky term. Apply comparable gating to moonlight. Keep all source intensities nonnegative.
- [x] **Define continuous artistic color curves.** Use periodic keyframes or analytic curves for ambient sky color, direct light color, exposure and sky reflection appearance. Interpolate in linear color space; handle the final keyframe and midnight wrap explicitly.

  Suggested calibration points:

  | Game time | Lighting intent |
  | --- | --- |
  | 00:00 | Cool night fill, moonlight |
  | 05:00 | Predawn blue tones |
  | 06:00 | Warm horizon, emerging solar light |
  | 09:00 | Neutral morning light |
  | 12:00 | Maximum daylight |
  | 17:00 | Gradually warmer sun |
  | 18:00 | Sunset and low direct intensity |
  | 20:00 | Night transition |

  Normalize the daytime result against the current terrain/water look. Select the exact curve values through visual comparisons rather than treating these hours as fixed visual requirements.

- [x] **Synchronize the celestial state.** Evaluate light directions, ambient radiance and source intensities once and expose the same snapshot to the material and render systems.
- [x] **Add clock debugging.** Provide pause, time scrubbing, time scale, day length, presets and readouts for both celestial elevations. Keep the clock functional when debug tools are disabled.

**Acceptance:** A complete cycle progresses correctly across midnight, can be paused and scrubbed, and supplies consistent lighting state without regenerating chunks.

### Phase 2 — Ambient and directional terrain lighting

See [Phase 2 measurements](benchmark/lighting.md#phase-2--ambient-and-directional-lighting).
`TerrainMaterial` retains the shared chunk mesh and packed tile format.
Workers use the spare tint R/G bytes for signed elevation gradients, with
alpha zero marking slope data. The elevation inspector retains opaque
grayscale and bypasses lighting. A strength of one maps the full elevation
range to one tile of relief. Border samples come from the generator halo.

`RenderSystems::PrepareResources` writes one shared `Rgba32Float`
texture when lighting changes. Its first five texels hold exposed ambient RGB
and slope strength, then direction and exposed radiance for each source.
Both materials use `lighting.wesl` at binding 7. The underwater floor stays
unlit. The surface applies flat diffuse lighting once to the water composite
and to land cutouts. Separate specular, sky and caustic responses remain
Phase 6 work. Replace the baseline multiplier when splitting those terms.

- [x] **Implement a shared linear lighting model.** Apply ambient fill and daylight/moonlight contributions to the terrain. Start with a flat ground normal and a visibility value of one, introducing spatial shadow visibility in later phases.
- [x] **Integrate with the existing chunk renderer.** Prefer existing material extensions or shared shaders. If the tilemap renderer cannot be extended conveniently, use a world-space illumination texture or a dedicated pre-water terrain composition pass. Preserve the current chunk batching.
- [x] **Separate albedo from illumination.** Keep original texture colors as base material data. Do not repeatedly multiply already-lit textures or modify atlas pixels every frame.
- [x] **Evaluate ground normals from elevation.** If elevation is suitable as a visual height field, calculate a normal from central differences, converting tile distances and elevation amplitudes into compatible world units. Reuse neighbor borders to avoid seams. Expose a slope-strength control and keep the flat-normal mode for comparison.

  ```text
  dh_dx = (h(x+step,y) - h(x-step,y)) / (2*step)
  dh_dy = (h(x,y+step) - h(x,y-step)) / (2*step)
  ground_normal = normalize((-dh_dx, -dh_dy, 1))
  ```

  If generated elevation is only a classification signal, use a modest artistic height scale rather than treating it as literal physical relief.

- [x] **Keep the night readable.** Tune the minimum ambient level, contrast and saturation using representative terrain and vegetation colors. Use a stable exposure or tonemapping policy so automatic brightness corrections do not cancel the perceived day/night transition.
- [x] **Integrate water with the first lighting baseline.** Pass the same ambient/solar/lunar state to the current water shader immediately. Begin with conservative changes to its existing lighting, then complete its physical and reflection integration in Phase 6.
- [x] **Preserve the pixel-perfect presentation.** Sample results on the logical world-pixel grid and keep atlas filtering nearest-neighbor. Lighting parameters may vary continuously without adding discrete color bands.

**Acceptance:** All terrain visibly responds to time of day, the original midday appearance remains recognizable, and the night remains navigable. Camera movement and chunk loading do not alter lighting at a fixed world location.

### Phase 3 — Procedural clouds and cloud shadows

This phase adds a moving cloud layer in a virtual plane above the world. The primary visible effect is cloud shadows on terrain, objects and water. The same cloud field contributes to the reflected sky later.

Do not render a dark screen-space overlay across the entire image. A cloud shadow represents partial occlusion of direct light, so it should interact with the lighting decomposition rather than indiscriminately darkening the finished image.

Terrain, packed objects and water sample the same two-octave value-noise
field at world-pixel centers. The three extra texels in the shared lighting
texture carry the cloud plane, shape, shadow strengths and debug view.
No separate pass or per-chunk cloud data. Cloud motion integrates virtual
delta in double precision, independently of the celestial clock. Wind edits
affect future displacement only. The noise lattice and uploaded offset wrap
at 4096 noise cells.

Defaults: 384 px feature size, 192 px altitude, 7 px/s wind toward 25°,
0.48 coverage control, 0.12 edge softness, and at most 36% solar / 12%
lunar attenuation. Coverage controls the noise threshold rather than an
exact area fraction. Both source projections cap ray distance at 1536 px and
fade to clear below a direction Z of 0.20. All current receivers use Z = 0.
F3 exposes shape, wind, altitude, independent pause, and density and solar
transmittance views.

`projected_cloud_density` can also evaluate upward reflected rays. Phase 6
will blend reflected sky radiance from that sample, and apply cloud
transmittance separately to direct glints and caustics. Until then, water
uses the Phase 2 composite with the same ambient/direct decomposition as land.

#### 3.1 Cloud field

- [x] **Create a continuous procedural cloud-density field.** Start with low-frequency gradient/value noise and two or three fBm octaves. Use a broad coverage threshold and smooth transitions; optionally introduce low-amplitude domain warping if cloud shapes look repetitive.
- [x] **Anchor clouds in world coordinates.** Use a deterministic seed, a shared noise origin and consistent coordinates across all chunks. The cloud pattern should be independent of chunk generation order.
- [x] **Animate cloud movement using wind.** Accumulate a world-space displacement from wind velocity and animation delta time. Accumulation prevents the entire cloud field jumping when the debug wind speed or direction changes. Keep this clock independently pausable.
- [x] **Expose shape controls.** Include coverage, density contrast, feature size, edge softness and optional detail scale. Use density in [0, 1] and choose coverage thresholds that do not abruptly switch the whole environment.
- [x] **Start with a shared shader evaluation.** If cloud noise becomes expensive because multiple materials evaluate it repeatedly, profile a viewport-centered or world-tiled cloud transmittance texture generated by a GPU pass. Store its exact world mapping, include a sampling margin, and keep its texel grid stable while the camera moves.

A conceptual noise field:

```wgsl
// fbm is the project's existing or independently implemented noise function.
let p = (cloud_plane_position - wind_displacement) / cloud_scale;
let density = smoothstep(
    coverage_threshold - edge_softness,
    coverage_threshold + edge_softness,
    fbm(p)
);
```

Use consistent noise ranges and ensure edge_softness is positive. The user controls can map coverage to an inverse threshold so increasing coverage produces more clouds.

#### 3.2 Solar shadow projection

- [x] **Project shadows using the actual light direction.** Model the clouds as a horizontal layer at height H. For a receiver at ground position P and height z, sample the cloud field at the intersection of the ray toward the sun with that plane:

  ```text
  t = (H - z) / sun_direction.z
  cloud_position = P.xy + t * sun_direction.xy
  ```

  Evaluate only when the sun is above the horizon and the cloud layer is above the receiver. This automatically shifts the cloud shadow projection as the sun moves.

- [x] **Handle low solar elevation.** Near the horizon, the projected offset can become arbitrarily large. Use a bounded sampling distance and smoothly blend to a stable low-sun approximation or fade the shadow contribution near the horizon. Keep the transition continuous.
- [x] **Convert density to direct-light transmittance.** A simple first model is:

  ```wgsl
  let transmittance =
      1.0 - clamp(cloud_density * cloud_shadow_strength, 0.0, 1.0);
  ```

  An exponential optical-depth model may be compared later. Multiply the solar direct diffuse and specular terms by this same transmittance.
- [x] **Maintain residual ambient light.** Keep the ambient contribution available under cloud shadows. Optionally adjust the global sky fill slightly based on overall cloud coverage, keeping local ambient attenuation weak.
- [x] **Evaluate lunar cloud shading.** Optionally sample the same layer toward the moon and apply a weaker, independently tunable attenuation. Cloud shadows should naturally become less prominent when direct celestial intensity is low.
- [x] **Preserve object and water coherence.** Sample the same cloud field using consistent receiver positions/heights. Avoid a separate water-only animated noise pattern for cloud shadows.
- [x] **Choose edge softness visually.** Sample the transmittance at stable world-pixel centers and allow continuous opacity changes. Compare sharp and soft transitions; broad cloud shadows should retain the retro presentation without becoming visibly striped.

#### 3.3 Reflected clouds and future weather integration

- [ ] **Expose cloud-density sampling to the sky model.** For a reflected ray traveling upward, intersect it with the same cloud plane and evaluate density at the resulting position. Use the clear-sky radiance and an approximate cloud radiance blended by density.
- [x] **Handle near-horizontal and downward rays.** Clamp ray distance or transition into a horizon approximation; do not treat a ray pointing away from the cloud plane as an intersection.
- [ ] **Avoid double attenuation.** A ray sampling cloud-covered sky already receives the corresponding sky radiance. Apply direct sun visibility to solar glints exactly once. Keep cloud-plane sampling separate from the surface's direct celestial transmittance.
- [x] **Expose reusable cloud parameters.** The future particle/weather systems can consume wind and coverage. Do not implement precipitation or a full weather simulator at this stage.

#### Initial cloud settings

These are experiment defaults and assume the nominal 16-world-pixel tile size. Adapt them to the actual world units.

| Parameter | Starting range |
| --- | --- |
| Cloud feature scale | 256–768 world pixels (16–48 tiles) |
| Wind speed | 3–10 world pixels per second |
| Coverage | Approximately 35–50%, tune visually |
| Maximum direct-light attenuation | 25–45% |
| Edge softness | Smooth threshold transition; start broad |
| Virtual cloud altitude | 128–256 world pixels above ground, configurable |
| Detail | 2–3 fBm octaves |
| Evaluation resolution | Logical world pixels; compare coarser cached field if necessary |

Large cloud groups should pass across multiple terrain features instead of looking like small animated spots. Avoid changing the cloud noise with camera coordinates or discrete frame-by-frame seeds.

**Acceptance:** A moving shadow can be followed across land and water without seams or camera-relative movement. When sunlight is disabled, the solar cloud contribution disappears. Cloud coverage changes reflected sky appropriately once Phase 6 is integrated.

### Phase 4 — Sprite lighting and auxiliary material maps

- [ ] **Introduce a reusable lit sprite model.** Prefer the project's existing rendering path, using SpriteMaterial/MaterialExtension2d if the installed Bevy version supports the required extension. Material2d on batched textured quads is an alternative where appropriate. Preserve alpha, sorting and batching.
- [ ] **Add an optional normal atlas.** Use normals in an explicitly documented tangent/world-space convention. Decode normal RGB from [0, 1] to [-1, 1], normalize the vector and transform it when a sprite is rotated or mirrored. Treat normal textures as linear data rather than sRGB color.
- [ ] **Provide a flat-normal fallback.** Sprites without normal data should still respond to ambient and direct illumination. Ground tiles may use elevation-derived normals; upright objects may use an artistic rounded or directional default where justified.
- [ ] **Prototype representative normal maps.** Begin with a few original or authorized assets such as a rock, tree canopy and small object. Compare manually authored maps and height-derived normals. Avoid deriving normals directly from brightness alone, since sprite colors and baked highlights do not reliably encode geometry.
- [ ] **Support auxiliary height and emissive information where useful.** Associate per-object approximate physical height, and optional pixel-level height/emission maps. Use heights for shadow reconstruction or proxy placement rather than sprite sorting alone.
- [ ] **Handle atlas padding and transformations.** Align auxiliary frames with their albedo frames, preserve pixel coordinates and ensure texture filtering does not read adjacent atlas entries. If a sprite flips or rotates, transform its tangent-space normals consistently.
- [ ] **Keep directional lighting subtle.** Existing pixel art may already contain painted shading. Reduce dynamic normal strength or use an appropriate base color map if combining dynamic shading with baked highlights makes the assets look unnatural.
- [ ] **Add local-light and cloud inputs.** All lit sprites should use the same shared environmental state. Later shadow and indirect-light textures must work without changing the asset format again.

**Acceptance:** Representative sprites respond to a moving sun and moon, their illumination agrees with the terrain and clouds, and unmodified sprites continue rendering correctly.

### Phase 5 — Dynamic object shadows

Implement a working projected-shadow baseline, then evaluate ray-traced visibility using the water's existing auxiliary scene if available. Keep both implementations selectable for comparison.

#### 5.1 Projected shadow baseline

- [ ] **Define casters and receivers.** Use approximate heights and footprint/shape data for trees, rocks and other objects. Define whether each type casts shadows, receives shadows and reflects light.
- [ ] **Calculate projected direction and length.** For a caster height h and light direction L, calculate a ground displacement proportional to `-h * L.xy / L.z`. Cap the maximum distance and smoothly fade direct-light shadows near the horizon to avoid unbounded projections.
- [ ] **Project a suitable caster shape.** Begin with a simple ellipse, footprint or a projected silhouette of the sprite, depending on its visual representation. A top-down alpha silhouette is only an approximation of a 3D caster; evaluate the result visually.
- [ ] **Render a shadow visibility field.** Use an offscreen target aligned with the world and logical pixel grid. Accumulate overlapping opaque shadows as a union (for example minimum visibility) instead of repeatedly multiplying dark overlays. Preserve a configurable penumbra or edge softness.
- [ ] **Apply shadows to direct illumination.** Keep ambient fill, emission and independent local lights separate. Solar and lunar visibility should be separate channels or passes so their contributions remain correct at twilight.
- [ ] **Include relevant offscreen casters.** Expand the caster query beyond the visible viewport by the supported shadow distance. Reuse chunk streaming information and define how missing geometry is handled so distant shadows do not flicker during loading.

#### 5.2 Hardware ray-traced shadows

- [ ] **Verify the ray-query backend.** Reuse the same logical device, supported adapter features and acceleration structures as the water if they actually exist. The ray-query stage must be optional on unsupported hardware.
- [ ] **Validate the geometry for shadow queries.** Reflection billboards may be sufficient for reflections but inaccurate as occluders. Compare simplified opaque volumes, crossed quads and existing alpha-cutout handling. Use appropriate instance masks where reflection and shadow geometry differ.
- [ ] **Reconstruct receiver positions.** Start with ground-plane receivers. For elevated sprite fragments, use separate receiver height data or evaluate visibility from a representative object position. A ground-only shadow map cannot represent correct self-shadowing or canopy illumination at arbitrary heights.
- [ ] **Trace a visibility ray toward each active source.** Offset the origin along a suitable normal or light direction to avoid self-intersection; bound the trace range and treat any accepted opaque hit as occlusion. Account for direction-dependent face handling and alpha-cutout policies where supported.
- [ ] **Generate a reusable shadow texture.** Start with one visibility ray per lighting texel for each active directional source. Compare logical, half and quarter resolution. Skip inactive sources below the horizon; evaluate soft shadows with multiple samples or a filtered approximation only after the hard-shadow baseline works.
- [ ] **Share static acceleration structures.** Keep reusable BLAS data and update TLAS instances when objects or loaded chunks change, rather than rebuilding it for changing sun direction alone. Coordinate updates with the reflection pass; include sufficient world bounds for both consumers.
- [ ] **Provide a fallback and capability readout.** Report the requested and effective shadow modes and any unsupported features. Continue rendering using projected shadows if the hardware path is unavailable.

Cloud transmittance and object visibility are independent multiplicative factors on each direct source. Avoid adding a second cloud overlay after the shadow pass.

**Acceptance:** Shadows change direction and length with the sun, remain aligned across camera movement, combine naturally with cloud shadows and influence the water. The ray-traced path is verified using actual geometry intersections if supported; otherwise record the technical blocker.

### Phase 6 — Water, celestial reflections and sky

Extend the existing water implementation instead of replacing its shading model or reintroducing the earlier nine-band depth palette and overly regular highlights.

- [ ] **Share the celestial state with water.** Replace fixed light directions/colors with the sun and moon states. Preserve the current continuous depth field, absorption model, world-space waves, surface normals, shoreline mask and foam.
- [ ] **Implement an analytic sky-radiance approximation.** Use a smooth directional gradient from horizon to zenith, dependent on time of day, with adjustable night radiance. Define sun and moon angular discs or smooth lobes using the dot product of a normalized view/reflection ray and the corresponding direction. Control angular radius and intensity to avoid excessively bright or moving isolated blobs.
- [ ] **Integrate reflected clouds.** Evaluate the cloud plane for upward sky rays using Phase 3. Render a subtle cloud-tinted sky reflection when a ray misses geometry. Keep sky/cloud color continuous across chunk boundaries and camera movement.
- [ ] **Update direct specular lighting.** Use the existing wave normals with both celestial directions; multiply the source contribution by its geometry visibility and cloud transmittance. Use roughness/highlight width controls to preserve the restrained motion achieved during water refinement.
- [ ] **Prevent sun/moon double counting.** Choose whether a celestial disc contributes through the analytic reflected sky or through a separate direct specular lobe. If both paths are retained, split their radiance or define the environment term without those discs.
- [ ] **Update hardware reflection hit shading if available.** Reuse the same scene coordinates and light model when shading proxy intersections. Include cloud transmittance and geometric visibility as appropriate. Begin with a simplified hit-material diffuse model and compare before increasing ray count.
- [ ] **Retain the existing view convention.** A physically overhead view of a horizontal water plane reflects mainly the sky. If the previous water implementation uses a stylized oblique reflected view, keep it consistent, document the approximation and avoid changing it solely to force the sun or moon into view.
- [ ] **Illuminate the underwater floor exactly once.** Determine whether the pre-water scene already contains lit terrain. Apply depth attenuation and refraction to that result without multiplying it by the world illumination again. If the floor is shaded directly inside the water material, evaluate its own lighting at that point.
- [ ] **Modulate caustics and foam.** Make caustics primarily dependent on direct light reaching the surface, with a depth falloff and cloud/object visibility. Shade foam with the ambient and directional state. Keep the opaque water mask and shoreline cutouts intact.
- [ ] **Integrate local sources later.** Ensure the water material can consume the same local-light field used by terrain and sprites. Evaluate direct highlights from nearby emitters if useful after Phase 7.

**Acceptance:** Day and night change the water coherently with the surrounding land. Passing clouds and object shadows suppress direct sunlight and glints. Sky reflections change smoothly, depth gradients remain natural, and no previous camera stability regressions occur.

### Phase 7 — Local lights and emissive effects

- [ ] **Define a reusable local-light representation.** Include world position, optional physical height, linear RGB color, intensity, radius, enabled state and whether the emitter casts shadows. Use Bevy ECS components for actual dynamic emitters and reuse the existing diagnostics infrastructure.
- [ ] **Create a reference light scene.** Place a few static emissive shapes or original/authorized props in a dark area near water. This suffices to validate point-light interaction before adding a character or particle system.
- [ ] **Implement bounded attenuation.** Start with a smooth finite-radius falloff and optional inverse-square behavior with a minimum distance. Apply the normal-dot-light factor where normals are available. Define intensity in consistent relative units.
- [ ] **Gather nearby lights efficiently.** Begin with a bounded list of relevant lights uploaded to a storage/uniform buffer; use world-space culling. Consider tiled light lists or a GPU accumulation texture only if measured cost warrants it.
- [ ] **Evaluate local occlusion.** Add an optional visibility ray or planar occlusion field using existing proxy geometry where suitable. Keep the unshadowed local-light baseline.
- [ ] **Add emission and bloom.** Emit linear HDR radiance from emissive material regions. Use Bevy's native 2D Bloom if compatible with the current camera/target configuration. Apply tonemapping once after lighting composition. Keep bloom subtle and independently toggleable.
- [ ] **Keep future particle integration simple.** Expose the environment/light-field sampling contract. Most particles can receive lighting without becoming light emitters; only selected emissive particles should contribute to the light list or emission field.

**Acceptance:** A colored emitter illuminates nearby terrain and sprites, is more apparent at night, and can be reflected by the water where the reflection implementation supports it. Emission does not disappear under unrelated sunlight or cloud shadows.

### Phase 8 — Experimental 2D global illumination

Investigate Radiance Cascades as a modern GPU-driven technique for radiance transport in a planar world. The Holographic Radiance Cascades (HRC) research provides an additional algorithmic direction. This is distinct from a uniform ambient term, direct light accumulation, bloom, and the hardware ray queries already used for water or shadows.

The initial planar experiment approximates transport in the game plane. It cannot, by itself, reproduce the full 3D transport of a sun located above a landscape or correct lighting at arbitrary receiver heights. Keep direct celestial lighting and geometric shadows from earlier phases.

#### 8.1 Minimal reference and scene representation

- [ ] **Build an isolated reference scene.** Use colored emitters, opaque occluders, a non-emissive colored reflector and a receiver. Include open areas and a narrow passage. Start at 128x128 or 256x256 lighting texels to keep debugging manageable.
- [ ] **Define a planar transport domain.** Use consistent world coordinates, a camera-centered domain snapped to the lighting grid, and a margin for offscreen transport. Choose a bounded maximum transport distance and a documented environment value at its far boundary.
- [ ] **Prepare emission, opacity and reflectance data.** Emission and blocker fields must represent physical transport semantics, not simply the final sprite colors. Transparent sprite pixels should not automatically become occluders. Determine which ground surfaces and elevated-object footprints are meaningful in the planar model.
- [ ] **Build a simple ray-integration reference.** Implement a small CPU or compute-shader reference that traces a fixed set of directions in the same 2D domain. Accumulate emitted radiance and transmittance along rays and use the same boundary condition as the proposed cascades. Use it to verify correctness on tiny scenes, not as the intended production workload.

#### 8.2 Radiance Cascades implementation

- [ ] **Define the cascade layout.** For each level specify probe spacing, angular direction count, radial interval start/end, atlas packing and sample indexing. Use the penumbra criterion and the chosen reference implementation to guide the spatial/angular tradeoff. Make the maximum level and domain reach explicit.
- [ ] **Evaluate ray segments.** Trace only the interval assigned to the current cascade using a simple grid traversal or a suitable distance-field acceleration. Record radiance and transmittance. If a distance field is used, validate its conservative stepping near thin occluders.
- [ ] **Merge adjacent intervals in the correct order.** Combine near and far intervals using the radiative transfer composition:

  ```text
  radiance_combined = radiance_near + transmittance_near * radiance_far
  transmittance_combined = transmittance_near * transmittance_far
  ```

  Account for angular correspondence and spatial interpolation between probe levels. Avoid interpolation across occlusion boundaries where it causes light leaking.

- [ ] **Schedule the GPU passes with Bevy.** Use the existing render device and compute pipeline infrastructure. Allocate cascade resources once per quality/domain configuration. Execute far-to-near merging with distinct read/write resources, or another dependency order required by the selected algorithm.
- [ ] **Resolve the radiance field.** Reconstruct incident illumination from the finest relevant probes. If integrating directional radiance with a planar normal, use the matching angular weights. For non-directional diffuse sprite lighting, define a bounded artistic reconstruction and explain the approximation.
- [ ] **Evaluate Holographic Radiance Cascades separately.** Read the published algorithm and compare its interval composition/layout to the regular implementation. Do not label the basic prototype HRC unless it implements that method.

#### 8.3 Indirect reflection and integration

- [ ] **Distinguish emitted transport from diffuse bounce.** Transport from emissive surfaces alone demonstrates radiance visibility and propagation. To demonstrate indirect diffuse illumination, calculate incident light at reflective surfaces, multiply it by bounded albedo/reflectance and use that reflected energy as the outgoing radiance source for a later transport iteration.
- [ ] **Prototype one diffuse bounce.** Use a separate source buffer for the first reflected contribution. Keep direct illumination and indirect buffers independent, and never feed the previous final composited image back into the next frame as an unbounded light source. If further bounces are introduced, account for attenuation and energy conservation.
- [ ] **Avoid counting local direct light twice.** Decide whether visible emission's direct transport comes from the cascades or the analytic local-light pass. For a first integration, retain analytic direct lighting and use cascades only for the isolated indirect-bounce contribution.
- [ ] **Integrate celestial energy only through the transport approximation.** If desired, inject light received by above-ground surfaces into diffuse-bounce sources using the existing sun/sky/shadow state. Document that the planar domain approximates their subsequent transport.
- [ ] **Compose the indirect term into the world.** Feed the resolved texture into lit terrain, sprite materials and the underwater floor when applicable. Keep any indirect addition bounded and ensure it is not multiplied into an already-lit pre-water texture a second time.
- [ ] **Compare quality and cost.** Test direct-only, emitted transport, one bounce and, optionally, HRC. Evaluate full and reduced lighting resolution, probe spacing, directional sampling, maximum ray range and memory usage.
- [ ] **Address temporal and streaming stability.** Ensure a moving camera does not drag probes through world space. Reuse stable grids or update snapped domains with margins. Avoid temporal accumulation until motion, changing lights and reset conditions are validated.

**Acceptance:** The experiment demonstrates light blocked by occluders and, when indirect lighting is enabled, visible bounded diffuse illumination caused by a non-emissive reflective surface. Compare against the small reference solver. Record light leaks, ringing, interpolation artifacts, approximation limits and performance. Preserve a working direct-lighting fallback even if the global-illumination experiment is too expensive or technically blocked.

## 5. Render dependencies and composition

Integrate with the established render sequence. The following is a conceptual ordering; the exact Bevy schedules and resource extraction hooks depend on the pinned version and existing render graph or render schedules.

```mermaid
flowchart TD
    A[World clock and cloud animation] --> B[Shared environment GPU state]
    C[Terrain and object data] --> D[Occluders and optional acceleration structures]
    B --> E[Cloud transmittance]
    D --> F[Sun and moon visibility]
    B --> F
    D --> G[Local light visibility]
    B --> H[Direct lighting and optional indirect bounce]
    E --> H
    F --> H
    G --> H
    H --> I[Illuminated terrain and underwater floor]
    B --> J[Sky and reflection pass]
    E --> J
    D --> J
    I --> K[Water shading and composition]
    J --> K
    H --> K
    K --> L[Remaining scene layers using shared light]
    L --> M[Optional HDR bloom and tonemapping]
    M --> N[Pixel-perfect presentation]
    N --> O[Debug/UI composition]
```

Key rules:

- Keep the existing visual Z-order, including shorelines, water occlusion and foreground objects. Draw eligible floor data before the water pass, and draw foreground layers according to the established sorting scheme.
- Prepare shared state and scene geometry before the passes that consume them. Avoid a frame of mismatch between the visible sun direction, shadows and reflections.
- Reuse intermediate textures where the format, resolution and lifetime are compatible. Separate attachments being written from textures sampled by the same pass.
- Perform lighting, absorption, reflection blending and bloom in the correct color space. Treat albedo textures as sRGB input and masks, depth, normals, visibility and light-data textures as linear data.
- Perform final tonemapping once for the world. Keep the debug UI and future game UI outside world lighting and bloom unless explicitly intended.
- Do not change the virtual camera resolution as a side effect of enabling lighting. Light textures may use their own resolution, but final sampling must map coherently to the world pixel grid.
- Maintain a bounded amount of work as the world streams. Do not process every generated chunk or allocate an unbounded light/occluder field.

## 6. Debug controls and diagnostic views

Extend the existing F3 development UI and optional debug-tools feature. Controls must edit the actual runtime configuration and support feature-by-feature comparisons without regenerating the terrain.

| Group | Controls and readouts |
| --- | --- |
| Time | Clock, day count, pause, time scale, day duration, time presets |
| Sun and moon | Computed direction/elevation, intensity, color, orbit tilt and lunar offset |
| Ambient and exposure | Ambient curve, night brightness floor, saturation, tonemapping mode |
| Clouds | Coverage, altitude, opacity, scale, edge softness, wind speed/direction, accumulated offset, lunar attenuation and pause |
| Sprites | Normal strength, fallback normal mode, material visualization |
| Shadows | Requested/effective mode, resolution, maximum range, penumbra, visibility, ray sample count |
| Water | Celestial sky, reflection mode, direct highlight contribution, cloud attenuation, caustics and foam response |
| Local lights | Active light count, source radius, falloff, shadowing and emission/bloom intensity |
| GI | Mode, probe spacing, cascades, ray directions, resolution, boundary range, bounce count and indirect intensity |
| System | Adapter/backend, feature support, memory allocations where available, CPU/GPU timings and frame-time history |

Diagnostic views should include:

- Terrain/sprite albedo, normals, receiver height and occluder geometry.
- Cloud density and projected cloud transmittance as distinct views.
- Solar, lunar and local-light visibility.
- Ambient, direct diffuse, specular, emission and indirect contributions.
- Underwater floor, water reflection hit/miss and reflected sky where available.
- GI emission/opacity/reflectance maps, cascade levels, radiance/transmittance and resolved indirect texture.

Provide independent switches for ambient, directional light, cloud shadows, object shadows, local lights, normal maps, celestial water lighting, bloom and GI. Freeze time and visual animation independently to reproduce an image. Bound diagnostic histories and show unavailable GPU timings as unavailable.

## 7. Initial quality settings and performance strategy

All values are initial experimental choices. They must be calibrated against the project and visual goals.

| Setting | Initial configuration |
| --- | --- |
| Full day length | 600 seconds at normal playback speed |
| Solar maximum elevation | 60–75 degrees, adjustable |
| Moon phase offset | Half of a game day initially |
| Relative ambient and direct intensities | Calibrate noon against the previous renderer and tune a readable night |
| Cloud shadows | Enabled after Phase 3, with moderate attenuation |
| Projected shadow resolution | Logical pixel grid |
| Ray-traced shadow resolution | Half logical width and height initially, compare full and quarter |
| Directional source shadow samples | One per active source/texel initially |
| Maximum shadow length | Bounded and configurable, start at 8–16 tiles |
| Local light falloff | Smooth finite radius |
| GI reference domain | 128x128 or 256x256 texels, bounded scene |
| GI production resolution | Select after profiling |
| Indirect bounce count | One experimental bounce |
| Bloom | Subtle optional HDR contribution |

Prefer shared material parameters, cached static geometry and GPU-side evaluation. Changing the time, sun direction or cloud wind should update relevant parameters, not trigger chunk regeneration, repeated atlas transfers or a full geometry rebuild.

Start with a 60 FPS reference target (16.67 ms total frame time) on the selected hardware, preferably the existing RTX 5060 machine when available. This is a profiling reference, not a measured result or a guarantee. Assign individual pass budgets after measuring the existing terrain/water baseline. Allow lower-cost configurations when hardware ray queries or advanced compute passes are unavailable.

## 8. Validation and benchmarking

### Functional correctness

- [ ] Test clock progression, midnight wrap, time seeking, pause/resume, invalid parameters and finite outputs.
- [ ] Test celestial direction normalization, solar visibility below the horizon and continuity of light curves at phase boundaries.
- [ ] Verify all rendering consumers use the same light state. Check for one-frame disagreement after time scrubbing.
- [ ] Compare daytime, twilight and night using the same camera position and seed.
- [ ] With time and visual animations frozen, repeat the earlier water camera-alignment test across chunk boundaries. Compare aligned overlapping pixels for unchanged world-space sampling; account explicitly for any feature using view-dependent sampling.
- [ ] Test cloud movement at fixed world coordinates and across unloaded or newly loaded chunks. Change wind without resetting the accumulated cloud displacement.
- [ ] Check that the cloud projection direction changes correctly with solar direction, stays finite close to the horizon and vanishes with the solar direct term.
- [ ] Test object shadow direction, capped length, multiple overlapping casters, offscreen geometry and chunk streaming.
- [ ] Verify mirrored/rotated sprites transform their normals correctly and retain their alpha edges.
- [ ] Confirm that underwater-floor lighting, specular and sky contributions are not counted twice.
- [ ] Check that a non-emissive colored reflector causes visible indirect illumination only when the bounce experiment is enabled.
- [ ] Check unsupported hardware behavior, requested/effective feature modes and resource lifetime during quality changes.
- [ ] Run formatting, lint and relevant tests. Build and run with and without debug tools.

### Visual regression scenes

Capture a fixed seed and location at dawn, noon, dusk and midnight; compare a narrow river, lake, forest and open terrain. Also capture a cloud passing across the shore, a tree moving into shadow as time changes, and a local colored emitter near water at night. Record short videos to assess temporal stability rather than relying only on still screenshots.

Measure the transition from the previous water implementation and check explicitly for depth banding, moving oval highlights, excessive cloud contrast, repeated cloud patterns, light leaking and loss of crisp pixel edges.

### Performance comparisons

Use a release build, fixed seed, camera route, virtual resolution, chunk streaming bounds, backend, adapter and driver. Warm up pipelines before collecting a fixed-duration sample. Record median and p95 frame time, and relevant GPU pass durations where supported. Use the same time-of-day/cloud configuration when comparing modes.

Measure incrementally:

1. Existing terrain and water baseline.
2. Ambient and directional lighting.
3. Procedural cloud shadows.
4. Lit sprites and normal maps.
5. Projected object shadows.
6. Ray-query shadows at different resolutions, if supported.
7. Celestial water integration and reflected clouds.
8. Local lights, emission and optional bloom.
9. Radiance transport and indirect diffuse bounce, at multiple quality settings.

Record render-resource memory, draw/dispatch counts, visible and offscreen caster counts, light counts, BLAS/TLAS rebuild costs where applicable, cloud texture generation cost and the cost of each GI stage. Compare a water-heavy area and a mostly dry area, including an ordinary daytime scene and a night scene with multiple local lights.

Do not infer GPU optimization from compilation success or from theoretical ray count alone. Document the effective quality settings, visual tradeoffs and measured results.

## 9. Milestone completion criteria

- [ ] The world has a configurable, continuous day/night cycle with coherent solar and lunar state.
- [ ] Terrain, sprites and water respond consistently to the same ambient and directional illumination.
- [ ] Procedural cloud shadows move in world space and affect the direct-light contribution over both land and water.
- [ ] Cloud coverage is reflected in the sky-radiance approximation consumed by water.
- [ ] Dynamic object shadows change with celestial direction/elevation and preserve pixel-perfect presentation.
- [ ] Hardware ray-traced shadows are demonstrated if the current hardware and renderer support the experiment; otherwise the blocker and working fallback are documented.
- [ ] Local lights and optional bloom can be demonstrated independently before adding the player.
- [ ] The GI experiment distinguishes direct light, emitted radiance transport and indirect diffuse bounce, with verified results or a documented unresolved technical blocker.
- [ ] Every major effect is independently configurable and inspectable through the existing optional debug tools.
- [ ] The renderer remains stable during camera movement, chunk streaming, resizing and time scrubbing, and the refined water appearance is preserved.
- [ ] Release-build visual and performance comparisons are recorded.

After this milestone, proceed to ambient particles using the shared environmental state for light, wind and emission. Then implement the player and its interactions, including water ripples, splashes and later movable light sources.

## 10. Technical references

Prefer source code and examples matching the pinned Bevy release.

- [Bevy — Custom Material 2D](https://bevy.org/examples/shaders/shader-material-2d/) — custom 2D shader inputs and material binding.
- [Bevy — Sprite Material](https://bevy.org/examples/shaders/sprite-material/) — sprite material extensions, where supported by the project's version.
- [Bevy — Pixel Grid Snapping](https://bevy.org/examples/2d-rendering/pixel-grid-snap/) — offscreen logical resolution and pixel-perfect presentation.
- [Bevy — Custom Post Processing](https://bevy.org/examples/shaders/custom-post-processing/) — custom passes and scene texture access; adapt the example to the installed 2D pipeline.
- [Bevy — Render to Texture](https://bevy.org/examples/3d-rendering/render-to-texture/) — offscreen targets and layer separation; use the existing 2D camera setup.
- [Bevy — Animated Shader](https://bevy.org/examples/shaders/animate-shader/) — passing time-dependent data to GPU shaders.
- [Bevy — 2D Bloom](https://bevy.org/examples/2d-rendering/bloom-2d/) — native bloom and tonemapping configuration.
- [Bevy — Compute Shader Game of Life](https://github.com/bevyengine/bevy/blob/main/examples/shader/compute_shader_game_of_life.rs) — compute pipeline integration patterns.
- [Bevy — Custom Diagnostic](https://bevy.org/examples/diagnostics/custom-diagnostic/) — runtime metrics.
- [Bevy — Solari example](https://github.com/bevyengine/bevy/blob/main/examples/3d/solari.rs) — 3D ray-tracing reference; not a ready-made 2D illumination solution.
- [wgpu — Features](https://docs.rs/wgpu/latest/wgpu/struct.Features.html) — validate experimental ray-query and other GPU feature support against the resolved version.
- [Radiance Cascades project and technical resources](https://radiance-cascades.com/) — algorithm descriptions, papers and implementation references.
- Freeman, Sannikov and Margel, [Holographic Radiance Cascades for 2D Global Illumination](https://arxiv.org/abs/2505.02041), 2025 — research on multilevel radiance transfer for dynamic 2D environments.
- Osborne and Sannikov, [Radiance cascades: a novel high-resolution formal solution for multidimensional non-LTE radiative transfer](https://doi.org/10.1093/rasti/rzae062), 2024 — theoretical motivation and spatial/angular sampling tradeoffs.

Project references: consult the current AGENTS.md, the existing Water Implementation Plan and the implemented water visual refinements before changing shared rendering behavior.
