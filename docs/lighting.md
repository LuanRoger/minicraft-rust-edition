# Minicraft Rust Edition — Day/Night and Environmental Lighting Implementation Plan

**Status:** Phases 0–8 implemented. Experimental planar GI is opt-in.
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

`projected_cloud_density` also evaluates upward reflected rays for both
environment reflections and hardware misses. Cloud radiance is blended
into the existing stylized sky color before Fresnel composition. The
surface's direct-light cloud transmittance does not multiply that reflected
sky again. Hardware hits retain their proxy shading. Direct celestial
specular and caustics remain Phase 6 work; the existing stylized glint
is part of the surface baseline and receives its direct attenuation once.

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

- [x] **Expose cloud-density sampling to the sky model.** For a reflected ray traveling upward, intersect it with the same cloud plane and evaluate density at the resulting position. Use the clear-sky radiance and an approximate cloud radiance blended by density.
- [x] **Handle near-horizontal and downward rays.** Clamp ray distance or transition into a horizon approximation; do not treat a ray pointing away from the cloud plane as an intersection.
- [x] **Avoid double attenuation.** A ray sampling cloud-covered sky already receives the corresponding sky radiance. Apply direct sun visibility to solar glints exactly once. Keep cloud-plane sampling separate from the surface's direct celestial transmittance.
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

The packed terrain material now binds one shared linear `Rgba8Unorm`
array alongside albedo. Each 8 × 8 layer uses the same integer texel and
layer index as the color array. Before compositing, sprite alpha masks
limit the map to actual object pixels. RGB stores a local unit normal
encoded from [−1, 1] to [0, 1], +X right, +Y up and +Z toward the viewer.
The shader reverses the tile UV transforms for the normal, accounting
for downward sheet Y. Alpha stores height in world pixels; zero preserves
ground shading. The shared light texture's ninth texel controls normal
strength and the F3 terrain view.

- [x] **Reusable lit sprites.** Use the existing chunk mesh, sorting and draw path.
- [x] **Optional normal data.** Generate the shared auxiliary atlas at startup.
- [x] **Flat fallback.** Flowers and objects with normals disabled use +Z. Ground retains its independent slope setting.
- [x] **Representative maps.** Differentiate a shallow height dome for canopies. Shape rock bevels, fern folds and cactus sides directly, independently of painted brightness.
- [x] **Height and emission.** Use physical receiver height for cloud projection. Trees and rocks share peak heights with reflection proxies. Current assets have zero emission.
- [x] **Alignment and transforms.** Use integer array loads and transform normals for mirrored and diagonal tile orientations.
- [x] **Subtle directional response.** Blend toward the authored normal at 0.35 by default. Compare Lit, Albedo, Normals and Height under F3 → Lighting · live.
- [x] **Lighting inputs.** `shade_receiver` accepts normal, world position, local irradiance and emission. It applies cloud attenuation to celestial light only. Local and emissive inputs remain zero until Phase 7.

See [Phase 4 measurements](benchmark/lighting.md#phase-4--sprite-lighting).

**Acceptance:** Representative sprites respond to a moving sun and moon, their illumination agrees with the terrain and clouds, and unmodified sprites continue rendering correctly.

### Phase 5 — Dynamic object shadows

Implement a working projected-shadow baseline, then evaluate ray-traced visibility using the water's existing auxiliary scene if available. Keep both implementations selectable for comparison.

Historical baseline, superseded by Phase 5.5: **Projected** is the default. **Hardware ray query** and **Off** are
available under F3 → **Shadows · live**. The scene snapshot covers the
union of the viewport and active trace margins, bounded by resident chunks.
Missing chunks contribute no casters until their streaming data arrives.
The field stores solar and lunar **occlusion** in R and G of a shared
`Rgba8Unorm` image. Terrain and water convert it to visibility and multiply
their direct solar and lunar terms independently of clouds. Ground pixels
receive object shadows; elevated sprite pixels bypass the ground field to
avoid projecting their own silhouettes back onto their canopies.

Projected shadows rasterize a softened capsule per exposed rock and tree
or cactus, with a lifted canopy start for taller casters. The path uses
maximum occlusion for overlap and computes penumbra at exact world-pixel
centers. Bank proxies remain reflection-only. Hardware shares the
reflection tracer and TLAS, using separate masks for crossed reflection
silhouettes and opaque box occluders. Crossed planes have little silhouette
from overhead, while volumes preserve cover from that angle. Boxes give
harder and more rectangular shadows; neither path traces sprite alpha.
Hardware traces one ray per active source per texel with an origin bias.
Half resolution is the hardware default. Full and quarter are comparisons;
the water reflection resolution is unchanged.

#### 5.1 Projected shadow baseline

- [x] **Define casters and receivers.** Use approximate heights and footprint/shape data for trees, rocks and other objects. Define whether each type casts shadows, receives shadows and reflects light.
- [x] **Calculate projected direction and length.** For a caster height h and light direction L, calculate a ground displacement proportional to `-h * L.xy / L.z`. Cap the maximum distance and smoothly fade direct-light shadows near the horizon to avoid unbounded projections.
- [x] **Project a suitable caster shape.** Begin with a simple ellipse, footprint or a projected silhouette of the sprite, depending on its visual representation. A top-down alpha silhouette is only an approximation of a 3D caster; evaluate the result visually.
- [x] **Render a shadow visibility field.** Use an offscreen target aligned with the world and logical pixel grid. Accumulate overlapping opaque shadows as a union (for example minimum visibility) instead of repeatedly multiplying dark overlays. Preserve a configurable penumbra or edge softness.
- [x] **Apply shadows to direct illumination.** Keep ambient fill, emission and independent local lights separate. Solar and lunar visibility should be separate channels or passes so their contributions remain correct at twilight.
- [x] **Include relevant offscreen casters.** Expand the caster query beyond the visible viewport by the supported shadow distance. Reuse chunk streaming information and define how missing geometry is handled so distant shadows do not flicker during loading.

#### 5.2 Hardware ray-traced shadows

- [x] **Verify the ray-query backend.** Reuse the same logical device, supported adapter features and acceleration structures as the water if they actually exist. The ray-query stage must be optional on unsupported hardware.
- [x] **Validate the geometry for shadow queries.** Reflection billboards may be sufficient for reflections but inaccurate as occluders. Compare simplified opaque volumes, crossed quads and existing alpha-cutout handling. Use appropriate instance masks where reflection and shadow geometry differ.
- [x] **Reconstruct receiver positions.** Sample ground-plane receivers. Elevated sprite pixels retain their separate height and cloud projection; elevated object-to-object visibility is outside the ground-field baseline.
- [x] **Trace a visibility ray toward each active source.** Offset the origin along a suitable normal or light direction to avoid self-intersection; bound the trace range and treat any accepted opaque hit as occlusion. Account for direction-dependent face handling and alpha-cutout policies where supported.
- [x] **Generate a reusable shadow texture.** Start with one visibility ray per lighting texel for each active directional source. Compare logical, half and quarter resolution. Skip inactive sources below the horizon; evaluate soft shadows with multiple samples or a filtered approximation only after the hard-shadow baseline works.
- [x] **Share static acceleration structures.** Keep reusable BLAS data and update TLAS instances when objects or loaded chunks change, rather than rebuilding it for changing sun direction alone. Coordinate updates with the reflection pass; include sufficient world bounds for both consumers.
- [x] **Provide a fallback and capability readout.** Report the requested and effective shadow modes and any unsupported features. Continue rendering using projected shadows if the hardware path is unavailable.

Cloud transmittance and object visibility are independent multiplicative factors on each direct source. Avoid adding a second cloud overlay after the shadow pass.

**Acceptance:** Shadows change direction and length with the sun, remain aligned across camera movement, combine naturally with cloud shadows and influence the water. The ray-traced path is verified using actual geometry intersections if supported; otherwise record the technical blocker.

### Phase 6 — Water, celestial reflections and sky

Extend the existing water implementation instead of replacing its shading model or reintroducing the earlier nine-band depth palette and overly regular highlights.

- [x] **Share the celestial state with water.** Reuse the sun and moon directions and radiance. Keep continuous depth, absorption, world-space waves, surface normals and shoreline artwork.
- [x] **Implement an analytic sky-radiance approximation.** Blend horizon to zenith by reflected ray elevation, using the current celestial palette. F3 Lighting adjusts night sky radiance. F3 Water adjusts glint width and intensity.
- [x] **Integrate reflected clouds.** Environment rays and hardware misses sample the same upward cloud projection, tinted by the current sky. Receiver visibility does not attenuate reflected sky.
- [x] **Update direct specular lighting.** Each source gets a smooth lobe based on alignment with the reflected wave ray. Cloud transmittance and object visibility independently attenuate each source.
- [x] **Prevent sun/moon double counting.** The analytic sky contains no discs; direct specular owns both highlights.
- [x] **Update hardware reflection hit shading.** Return proxy albedo and hit distance in the existing half-resolution target, now `Rgba16Float`. Shade the reconstructed hit with ambient and directional diffuse light and cloud visibility at hit altitude. Ground-field occlusion fades over the first 8 px of height to limit self-shadow artifacts. No extra rays.
- [x] **Retain the existing view convention.** Sky reflections and glints both use the stylized oblique incident ray. The default remains 20° above horizontal; an overhead view shows more zenith.
- [x] **Illuminate the underwater floor exactly once.** The pre-water target contains unlit sand. Light the accepted refraction sample at its world position, then apply depth transmission.
- [x] **Modulate caustics and foam.** Caustics add depth-faded light from the sun reaching the water surface. Foam uses ambient and both directional sources. Wet masks and authored shore cutouts are unchanged.
- [x] **Integrate local sources.** Water, foam, refracted sand and reflected proxies share the local-light field. Reflected rays also test luminous cores.

**Acceptance:** Day and night change the water coherently with the surrounding land. Passing clouds and object shadows suppress direct sunlight and glints. Sky reflections change smoothly, depth gradients remain natural, and no previous camera stability regressions occur.

See [Phase 6 validation](benchmark/lighting.md#phase1-6--celestial-water) for the
day/night comparison, chunk crossing and unsupported-device fallback.

### Phase 7 — Local lights and emissive effects

The seed 42 reference scene places amber and cyan lights on the starting
shore and a higher rose light among the trees. See **F3 → Local lights · live**.
The scene is enabled by default and remains fixed in world space across
seed changes. Disable the demo for other worlds. Local occlusion starts
off. The light, emission and bloom controls operate independently.

`lighting::local::LocalLight` uses `GlobalTransform` XY and explicit height,
radius and core radius in world pixels. RGB is linear. Intensity is peak
relative diffuse irradiance at normal incidence. The attenuation multiplier
is `max(0, 1 − distance² / radius²)^falloff`, with exponent 2 by default.
The incident vector uses a one-pixel minimum divisor. Emission has its
own linear multiplier. Set core radius to zero for an invisible source.

The CPU culls against the padded view and hardware trace margin and
selects up to eight lights, prioritizing visible centers and then nearby
ones. A fixed list extends the shared unfiltered float light texture;
this avoids a new material binding or per-chunk light uploads. Each light
optionally references the eight nearest streamed proxy cylinders in range.
The occlusion test uses segment height at closest planar approach. It can
miss distant blockers in dense groups; it does not trace individual leaves.
Water tests reflected rays against luminous spheres, stopping at hardware
hits when available. Environment reflections have no geometry depth.

`local_irradiance(receiver, normal)` in `lighting.wesl` is available to
future particle materials that bind the shared light map. Receiving light
requires no ECS emitter. `shade_receiver` includes this term already;
pass only additional irradiance and independent emission. World-camera
HDR uses Bevy additive bloom with a linear threshold of 1, then a single
linear tonemapping pass to preserve the existing palette. The floor and
presentation cameras, including egui, stay outside the bloom pass.

- [x] **Define a reusable local-light representation.** ECS components provide world position, height, color, intensity, radius, enabled state and shadow eligibility.
- [x] **Create a reference light scene.** Three emissive diamonds near the starting shoreline.
- [x] **Implement bounded attenuation.** Finite-radius smooth falloff with normal-dot-light weighting.
- [x] **Gather nearby lights efficiently.** Cull in world space and upload a bounded list to the shared light texture.
- [x] **Evaluate local occlusion.** Optional segment tests against streamed proxies, with an unshadowed baseline.
- [x] **Add emission and bloom.** Independent linear HDR emission, native 2D bloom and one world tonemapping pass.
- [x] **Keep future particle integration simple.** Expose the shared irradiance sampling contract without requiring emitter components on receivers.

**Acceptance:** A colored emitter illuminates nearby terrain and sprites, is more apparent at night, and can be reflected by the water where the reflection implementation supports it. Emission does not disappear under unrelated sunlight or cloud shadows.

### Phase 8 — Experimental 2D global illumination

**Implemented:** [Reference comparison and performance](benchmark/lighting.md#phase-8--planar-radiance-cascades).
F3 exposes direct only (default), emitted preview and one bounce. Compute
limits gate the experiment. Direct mode releases the scene and GPU targets.
The 128 × 128 reference uses two emitters, a split absorbing wall and
green and red reflectors. In the world, rock faces and plant stems use
opaque footprints with bounded reflectance. Open ground and water receive
light without blocking rays. The sources are emissive cores; celestial
energy injection remains optional and disabled.

The grid snaps to eight cells using Euclidean division. Padding on each
side is twice the range plus 12 cells, subject to a 768-cell axis cap.
Large views can lose edge coverage. Rays leaving the grid or reaching
the range limit see black with unit remaining transmittance. Changed
footprints, lights and grid origins invalidate the CPU material snapshot.
No history is reused for illumination.

| Level | Spacing (cells) | Directions | DDA interval (cells) |
| --- | ---: | ---: | --- |
| 0 | 1 | D = 4 or 8 | [0, 2) |
| 1 | 2 | 4D | [2, 8) |
| 2 | 4 | 16D | [8, R), R = 16–48 |

Doubling spacing and quadrupling angular density keeps the sample count
constant while resolving smaller angular features at distance. Each of
two alternating buffers packs row-major probes with contiguous directions.
For each fine bin, average four adjacent parent directions and interpolate
four parent positions. Opaque near hits terminate before interpolation.
The finest full-circle mean approximates isotropic incident light. Reflectors
multiply it by RGB albedo into a separate source buffer. The second sweep
traces only that energy. Terrain, sprites, water and refracted sand add its
scaled mean capped at one per channel to their analytic irradiance.

[Holographic Radiance Cascades, §4](https://arxiv.org/abs/2505.02041)
builds longer intervals from shorter ones on directional grids and
propagates fluence back across four quadrants. This experiment traces
each radial band independently and merges toward fine probes. HRC would
require different storage and scheduling; it was reviewed separately
and has no measured performance result here.

Investigate Radiance Cascades as a modern GPU-driven technique for radiance transport in a planar world. The Holographic Radiance Cascades (HRC) research provides an additional algorithmic direction. This is distinct from a uniform ambient term, direct light accumulation, bloom, and the hardware ray queries already used for water or shadows.

The initial planar experiment approximates transport in the game plane. It cannot, by itself, reproduce the full 3D transport of a sun located above a landscape or correct lighting at arbitrary receiver heights. Keep direct celestial lighting and geometric shadows from earlier phases.

#### 8.1 Minimal reference and scene representation

- [x] **Build an isolated reference scene.** Use colored emitters, opaque occluders, a non-emissive colored reflector and a receiver. Include open areas and a narrow passage. Start at 128x128 or 256x256 lighting texels to keep debugging manageable.
- [x] **Define a planar transport domain.** Use consistent world coordinates, a camera-centered domain snapped to the lighting grid, and a margin for offscreen transport. Choose a bounded maximum transport distance and a documented environment value at its far boundary.
- [x] **Prepare emission, opacity and reflectance data.** Emission and blocker fields must represent physical transport semantics, not simply the final sprite colors. Transparent sprite pixels should not automatically become occluders. Determine which ground surfaces and elevated-object footprints are meaningful in the planar model.
- [x] **Build a simple ray-integration reference.** Implement a small CPU or compute-shader reference that traces a fixed set of directions in the same 2D domain. Accumulate emitted radiance and transmittance along rays and use the same boundary condition as the proposed cascades. Use it to verify correctness on tiny scenes, not as the intended production workload.

#### 8.2 Radiance Cascades implementation

- [x] **Define the cascade layout.** For each level specify probe spacing, angular direction count, radial interval start/end, atlas packing and sample indexing. Use the penumbra criterion and the chosen reference implementation to guide the spatial/angular tradeoff. Make the maximum level and domain reach explicit.
- [x] **Evaluate ray segments.** Trace only the interval assigned to the current cascade using a simple grid traversal or a suitable distance-field acceleration. Record radiance and transmittance. If a distance field is used, validate its conservative stepping near thin occluders.
- [x] **Merge adjacent intervals in the correct order.** Combine near and far intervals using the radiative transfer composition:

  ```text
  radiance_combined = radiance_near + transmittance_near * radiance_far
  transmittance_combined = transmittance_near * transmittance_far
  ```

  Account for angular correspondence and spatial interpolation between probe levels. Avoid interpolation across occlusion boundaries where it causes light leaking.

- [x] **Schedule the GPU passes with Bevy.** Use the existing render device and compute pipeline infrastructure. Allocate cascade resources once per quality/domain configuration. Execute far-to-near merging with distinct read/write resources, or another dependency order required by the selected algorithm.
- [x] **Resolve the radiance field.** Reconstruct incident illumination from the finest relevant probes. If integrating directional radiance with a planar normal, use the matching angular weights. For non-directional diffuse sprite lighting, define a bounded artistic reconstruction and explain the approximation.
- [x] **Evaluate Holographic Radiance Cascades separately.** Read the published algorithm and compare its interval composition/layout to the regular implementation. Do not label the basic prototype HRC unless it implements that method.

#### 8.3 Indirect reflection and integration

- [x] **Distinguish emitted transport from diffuse bounce.** Transport from emissive surfaces alone demonstrates radiance visibility and propagation. To demonstrate indirect diffuse illumination, calculate incident light at reflective surfaces, multiply it by bounded albedo/reflectance and use that reflected energy as the outgoing radiance source for a later transport iteration.
- [x] **Prototype one diffuse bounce.** Use a separate source buffer for the first reflected contribution. Keep direct illumination and indirect buffers independent, and never feed the previous final composited image back into the next frame as an unbounded light source. If further bounces are introduced, account for attenuation and energy conservation.
- [x] **Avoid counting local direct light twice.** Decide whether visible emission's direct transport comes from the cascades or the analytic local-light pass. For a first integration, retain analytic direct lighting and use cascades only for the isolated indirect-bounce contribution.
- [ ] **Integrate celestial energy only through the transport approximation.** If desired, inject light received by above-ground surfaces into diffuse-bounce sources using the existing sun/sky/shadow state. Document that the planar domain approximates their subsequent transport.
- [x] **Compose the indirect term into the world.** Feed the resolved texture into lit terrain, sprite materials and the underwater floor when applicable. Keep any indirect addition bounded and ensure it is not multiplied into an already-lit pre-water texture a second time.
- [x] **Compare quality and cost.** Test direct-only, emitted transport, one bounce and, optionally, HRC. Evaluate full and reduced lighting resolution, probe spacing, directional sampling, maximum ray range and memory usage.
- [x] **Address temporal and streaming stability.** Ensure a moving camera does not drag probes through world space. Reuse stable grids or update snapped domains with margins. Avoid temporal accumulation until motion, changing lights and reset conditions are validated.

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

## Phase 5.5 — Shadow visual refinement

**Implementation:** Sprite silhouettes with contact are the only shadow
technique, enabled by default and switchable in F3. The legacy comparison
implementations were removed; their historical results remain in
[measurements and visual checks](benchmark/lighting.md#phase-55--shadow-refinement).
The global virtual-height multiplier defaults to 1.55; per-object reach
limits are unchanged. Shadows use logical pixels.
The target encodes occlusion in RGB (solar, lunar, ambient contact) and
uses A for diagnostics. Maximum blending takes the strongest coverage.
Ground and water receive shadows. Elevated pixels retain their cloud
lighting. Flowers and banks cast no directional shadows.

The worker emits one variant and exposed edge bits per caster. An
immutable 16² mask array uses the embedded sprites, a reconstructed
isolated rock and a solid boundary mask. The pivot is the midpoint
of the lowest occupied row, with explicit Y overrides for fern and rock.
Tree variants share alpha, with separate dimensions.
Projection rotates the mask's width perpendicular to the horizontal
light direction and scales its height by `reach * tanh(raw / reach)`.
The footprint stays fixed. Exposed cliff faces sweep along the same
displacement. Penumbra uses five nearest samples within 1.25 px, fading
to zero at the base. Contact modulates ambient only. Solar and lunar
weights fade over Z = 0.02–0.20; lunar occlusion peaks at 65%.

Hardware water reflections retain their independent ray-query geometry.
The shadow toggle does not disable or change water reflection settings.

### Objective

Improve the visual fidelity, spatial consistency and physical plausibility
of object shadows while preserving the pixel-art presentation.

The current implementation introduces several visual limitations:

- Identical capsule-shaped shadows across different object types.
- Artificial separation between shadow casters and their shadows.
- Excessively long shadows near sunrise and sunset.
- Excessive softness relative to the logical pixel resolution.
- Rectangular hardware ray-traced shadows caused by opaque box geometry.

Preserve the existing lighting architecture, celestial simulation,
chunk lifecycle and GPU infrastructure wherever possible.

The implementation should provide two independently comparable paths:

1. Sprite-based projected shadows.
2. Hardware ray-traced shadows using improved geometric representations.

Both paths should consume the same object metadata, physical dimensions,
ground anchors and celestial lighting information.

### 5.5.1 — Shadow caster representation

- [x] **Introduce per-object shadow caster metadata.**

  Associate each supported object type with a description of its physical
  dimensions and shadow behavior. Reuse existing object definitions and
  asset metadata whenever possible.

  Suggested conceptual representation:

  ```rust
  pub struct ShadowCasterDefinition {
      pub ground_pivot: Vec2,
      pub footprint: Vec2,
      pub virtual_height: f32,
      pub max_shadow_length: f32,
      pub shadow_opacity: f32,
      pub contact_shadow_strength: f32,
      pub alpha_cutoff: f32,
      pub casts_shadow: bool,
      pub receives_shadow: bool,
  }
  ```

  Keep these properties independent from sprite rendering order and
  Bevy's Transform Z coordinate.

  Store reusable definitions per asset variant instead of duplicating
  identical metadata for every object instance.

- [x] **Define object-specific physical dimensions.**

  Introduce configurable dimensions based on visual scale and object
  classification.

  Initial experimental values, assuming 16 × 16 logical pixel tiles:

  | Object | Virtual height | Maximum shadow length |
  | --- | ---: | ---: |
  | Large tree | 16 px | 32 px |
  | Small tree | 12 px | 24 px |
  | Cactus | 10 px | 20 px |
  | Bush | 4 px | 8 px |
  | Small rock | 3 px | 6 px |
  | Large rock | 8 px | 16 px |
  | Grass decoration | 1 px | 2 px |

  Read dimensions from the existing world configuration and scale these
  values accordingly.

  Allow very small decorative objects to disable directional shadow
  casting completely when their contribution is visually insignificant.

- [x] **Distinguish individual objects from continuous terrain.**

  Trees, bushes, cacti and isolated rocks should use individual caster
  definitions.

  Connected rock formations, walls and elevated terrain should use
  continuous boundary geometry or a height field when available.

  Avoid generating individual overlapping projected silhouettes for
  every tile belonging to the same continuous formation.

- [x] **Reuse existing chunk processing.**

  Generate static shadow instance data alongside existing chunk geometry
  or surface-object extraction.

  Upload static caster information when chunks become available and
  release the corresponding GPU resources when they are unloaded.

  Changing the sun direction, moon direction or time of day must not
  regenerate the terrain or rebuild static caster data.

### 5.5.2 — Ground pivot and projection anchoring

- [x] **Replace relative shadow offsets with ground-based anchoring.**

  Remove the existing projection offset that starts tree shadows at
  approximately 35% of their projected length.

  Every directional shadow must originate from the physical contact
  position between the object and the ground.

  Define the ground pivot using normalized sprite coordinates.

  Suggested defaults, assuming UV coordinates with the origin at the
  top-left corner:

  | Object | Ground pivot |
  | --- | --- |
  | Tree | (0.50, 0.95) |
  | Cactus | (0.50, 0.95) |
  | Bush | (0.50, 0.80) |
  | Rock | (0.50, 0.75) |

  These values are artistic starting points. Inspect the actual sprite
  bounds and transparent padding before finalizing them.

- [x] **Support automatic pivot estimation.**

  When explicit metadata is unavailable, inspect the sprite alpha mask
  during asset loading.

  Determine the lowest occupied pixel rows and estimate the horizontal
  center of the ground-contact region.

  Use this information to calculate an approximate ground pivot.

  Allow manual overrides for irregular sprites, asymmetric objects and
  trees whose canopy extends below the visible trunk.

  Cache the calculated pivot per sprite variant.

- [x] **Guarantee projection continuity at the anchor.**

  The projection transformation must satisfy:

  ```text
  projected_position(ground_pivot) = ground_world_position
  ```

  Changing the light direction or elevation must never introduce a
  translation of the ground anchor.

  Perform the projection in world coordinates before applying camera
  transformations or logical pixel snapping.

### 5.5.3 — Sprite silhouette extraction

- [x] **Reuse the existing sprite alpha channel.**

  Replace capsule-based shapes with the actual alpha silhouette of each
  shadow-casting sprite.

  Reuse the existing texture atlas, UV rectangles and sprite frame
  information whenever possible.

  A dedicated shadow fragment shader should sample the sprite alpha
  channel and reject transparent fragments.

  Conceptual WGSL:

  ```wgsl
  let alpha = textureSample(
      sprite_texture,
      sprite_sampler,
      atlas_uv
  ).a;

  if alpha < alpha_cutoff {
      discard;
  }
  ```

  Use nearest-neighbor filtering for the original pixel-art mask.

  Start with an alpha cutoff of 0.5 and expose it for experimentation.

  Verify that atlas alpha actually represents transparency. Assets
  containing opaque background pixels may require a dedicated mask.

- [x] **Preserve negative spaces in the silhouette.**

  Transparent regions between branches, leaves, cactus arms and other
  sprite features should remain transparent in the projected shadow.

  Avoid replacing complex silhouettes with their bounding rectangles
  or convex hulls unless an explicit lower-quality mode is selected.

- [x] **Support dedicated shadow masks where necessary.**

  Allow individual object types to provide an auxiliary shadow mask
  when their visible sprite does not adequately represent their
  projected shape.

  This is particularly useful for trees whose artwork combines a
  top-down canopy with a partially side-facing trunk.

  Keep the sprite alpha channel as the default fallback.

- [x] **Cache reusable silhouette data.**

  If additional preprocessing is required, perform it during asset
  loading rather than during frame rendering.

  Cache results using the asset identity, atlas frame and relevant
  shadow configuration.

  Avoid CPU-side texture readbacks during normal gameplay.

### 5.5.4 — Directional silhouette projection

- [x] **Implement GPU-based silhouette projection.**

  Project the sprite silhouette using a vertex shader or an equivalent
  GPU transformation.

  Reuse shared quad geometry and per-instance data where possible.

  Each instance should provide:

  - Ground world position.
  - Ground pivot.
  - Sprite dimensions.
  - Texture atlas coordinates.
  - Virtual object height.
  - Maximum shadow length.
  - Object-specific projection parameters.

  Use the shared celestial direction already calculated by the
  environment lighting system.

- [x] **Calculate the projection direction.**

  Assuming the light vector points from the receiver toward the
  celestial source and physical height uses the Z axis:

  ```wgsl
  let horizontal_light = light_direction.xy;
  let horizontal_length = length(horizontal_light);

  let shadow_direction =
      -horizontal_light / max(horizontal_length, 0.0001);
  ```

  Handle near-vertical light directions without normalizing zero-length
  vectors or producing unstable orientations.

- [x] **Project the silhouette relative to its ground pivot.**

  Treat the vertical position of each sprite vertex as an approximation
  of its physical height.

  Pixels near the ground should experience little displacement.
  Pixels near the top should receive the largest displacement.

  Suggested conceptual transformation:

  ```wgsl
  let local = local_uv - ground_pivot;

  let height_ratio = clamp(
      -local.y / max(ground_pivot.y, 0.001),
      0.0,
      1.0
  );

  let projected_height =
      height_ratio * shadow_length;

  let lateral_offset =
      vec2<f32>(local.x * sprite_width, 0.0);

  let projected_position =
      ground_position
      + lateral_offset
      + shadow_direction * projected_height;
  ```

  This is a simplified projection model. A sprite with a fixed lateral
  axis can collapse into a thin line when the shadow direction aligns
  with that axis.

  Evaluate a light-relative projection basis to avoid this degeneracy:

  ```wgsl
  let lateral_direction = vec2<f32>(
      -shadow_direction.y,
       shadow_direction.x
  );

  let projected_position =
      ground_position
      + lateral_direction * local.x * sprite_width
      + shadow_direction * projected_height;
  ```

  This alternative effectively orients the projected silhouette around
  the shadow direction.

  Compare both methods, especially for asymmetric sprites. Use a
  footprint-based fallback or a small near-overhead projection when
  the horizontal light direction becomes negligible.

- [x] **Preserve a minimum physical footprint.**

  Near midday, the silhouette can become excessively compressed as
  the projected shadow length approaches zero.

  Blend the directional projection toward the object's physical
  footprint and contact shadow during high solar elevation.

  Avoid introducing discontinuous rotations or sudden changes in
  the visible shadow orientation.

- [x] **Support object-specific projection behavior.**

  Trees may benefit from separate trunk and canopy masks.

  Project the trunk continuously from the ground and position the
  canopy shadow according to the approximate canopy height.

  Rocks should use a lower virtual height and a more compact projection.

  Bushes should retain a relatively broad footprint with limited
  directional displacement.

  Evaluate these specialized representations only where the shared
  silhouette model produces noticeable artifacts.

### 5.5.5 — Shadow length and celestial elevation

- [x] **Replace the global 192-pixel shadow limit.**

  Calculate the theoretical shadow length from the physical height
  and celestial direction.

  ```wgsl
  let raw_length =
      object_height
      * length(light_direction.xy)
      / max(light_direction.z, 0.05);
  ```

  Skip directional shadow evaluation when the corresponding light
  source is below the horizon or has negligible intensity.

- [x] **Introduce smooth length saturation.**

  Apply an object-specific maximum using a smooth saturation function.

  ```wgsl
  let max_length = max(
      caster.max_shadow_length,
      0.001
  );

  let shadow_length =
      max_length * tanh(raw_length / max_length);
  ```

  This preserves relatively natural projection behavior at high
  elevations while preventing excessively long shadows during
  sunrise and sunset.

  Expose a global multiplier in the debug interface for artistic
  calibration.

- [x] **Control horizon visibility independently.**

  Fade directional shadow influence as the celestial light approaches
  the horizon.

  ```wgsl
  let horizon_visibility = smoothstep(
      0.02,
      0.20,
      light_direction.z
  );
  ```

  Treat these thresholds as initial experimental values.

  Coordinate this factor with the existing direct-light intensity
  curve to avoid applying the same attenuation twice.

- [x] **Handle solar and lunar shadows independently.**

  Use the corresponding direction, elevation, intensity and visibility
  for each celestial source.

  Avoid selecting the active source through an abrupt time-of-day
  threshold.

  During twilight, allow both sources to contribute according to
  their individual lighting intensities.

  Lunar shadows should generally remain less visually prominent.

### 5.5.6 — Contact shadows and ambient occlusion

- [x] **Introduce an independent contact shadow contribution.**

  Generate a small, stationary occlusion region beneath each supported
  object to establish visual contact with the ground.

  This contribution should remain visible when directional shadows
  become short or disappear under diffuse lighting.

  Use an object-specific footprint rather than a shared directional
  shadow shape.

- [x] **Generate contact shadows procedurally.**

  Start with an elliptical distance function evaluated in local
  object coordinates.

  ```wgsl
  let relative_position =
      world_position - ground_position;

  let normalized_position =
      relative_position / footprint_radius;

  let distance = length(normalized_position);

  let contact_occlusion =
      1.0 - smoothstep(0.25, 1.0, distance);
  ```

  Apply an object-specific strength and optionally derive the footprint
  from a dedicated ground-contact mask.

  Suggested initial parameters:

  | Object | Radius X/Y | Strength |
  | --- | --- | ---: |
  | Large tree | 5 × 3 px | 0.25 |
  | Small tree | 4 × 2 px | 0.20 |
  | Bush | 4 × 2 px | 0.15 |
  | Rock | 3 × 2 px | 0.20 |
  | Cactus | 2 × 1 px | 0.15 |

- [x] **Integrate contact shadows into ambient illumination.**

  Treat this effect as an artistic approximation of ambient occlusion.

  Apply it primarily to ambient and indirect diffuse contributions.

  ```wgsl
  let ambient_visibility =
      1.0 - contact_occlusion * contact_strength;

  let ambient_contribution =
      ambient_light * ambient_visibility;
  ```

  Keep direct shadow visibility, ambient occlusion and emissive
  material contributions independent.

  Avoid excessive darkening if a later global illumination solution
  already accounts for the same occlusion.

- [x] **Cache static contact shadows where beneficial.** Evaluated the
  memory and invalidation costs; retained instanced contact in the same
  draw. The benchmark records the comparison and its limits.

  Static objects do not require their contact shadows to be recalculated
  whenever the celestial direction changes.

  Evaluate generating a chunk-level ambient occlusion texture during
  chunk preparation.

  Include sufficient neighbor information to support shadows crossing
  chunk boundaries.

  Compare this approach against instanced runtime rendering before
  selecting the default implementation.

### 5.5.7 — Shadow softness and pixel-perfect presentation

- [x] **Render shadow visibility at logical world resolution.**

  Align the shadow target with the existing pixel-perfect rendering
  pipeline.

  Preserve floating-point precision during projection and evaluate
  final visibility at logical pixel centers.

  Avoid independently rounding each projected vertex, which can cause
  silhouette deformation during slow light movement.

- [x] **Implement distance-dependent penumbra.**

  Shadows should remain relatively sharp near the contact point and
  become slightly softer toward their extremities.

  Approximate the penumbra using the projected height ratio or
  distance from the ground pivot.

  ```wgsl
  let penumbra = mix(
      minimum_penumbra,
      maximum_penumbra,
      height_ratio
  );
  ```

  Initial settings:

  | Parameter | Value |
  | --- | ---: |
  | Minimum penumbra | 0 logical pixels |
  | Maximum penumbra | 1.5 logical pixels |
  | Maximum experimental softness | 2 logical pixels |

  Prefer a small, bounded sampling kernel.

  When filtering a shared visibility texture, preserve any required
  penumbra metadata in a separate channel or calculate softness during
  individual caster evaluation.

  Avoid applying an unrestricted Gaussian blur to the entire shadow
  texture.

- [x] **Evaluate signed distance field silhouette filtering.**

  As an optional experiment, generate a signed distance field for
  each reusable sprite shadow mask.

  Use the signed distance to control the coverage and softness of
  projected edges.

  Account for projection scale and anisotropic transformations when
  converting mask distance into world-space penumbra width.

  Compare this implementation against conventional alpha-mask sampling.

  SDF generation should occur during asset preparation and should not
  be repeated every frame.

- [x] **Preserve pixel-art readability.**

  Avoid high-resolution blurry shadows that visually conflict with the
  low-resolution terrain and sprites.

  Allow continuous shadow opacity while preserving the spatial pixel
  grid.

  Keep shadow softness configurable independently from the water,
  cloud and post-processing effects.

### 5.5.8 — Shadow accumulation and lighting composition

- [x] **Render directional visibility into a dedicated target.**

  Prefer storing illumination visibility instead of directly drawing
  semi-transparent black shapes onto the final scene.

  A conceptual visibility representation:

  | Channel | Responsibility |
  | --- | --- |
  | R | Solar visibility |
  | G | Lunar visibility |
  | B | Contact/ambient visibility |
  | A | Optional filtering metadata |

  Separate textures may be used when update frequencies, precision
  requirements or blending operations differ.

  Evaluate normalized single-channel or multi-channel formats where
  compatible with the existing rendering pipeline.

- [x] **Prevent excessive shadow accumulation.**

  Multiple overlapping opaque shadows must not repeatedly darken
  the same region beyond the intended visibility.

  For the artistic projected-shadow baseline, evaluate minimum
  visibility accumulation:

  ```wgsl
  let combined_visibility = min(
      existing_visibility,
      incoming_visibility
  );
  ```

  Implement this through a compatible GPU blend operation or a separate
  accumulation pass.

  Avoid sampling and writing the same render attachment simultaneously.

  Treat minimum visibility as an approximation for partially transparent
  occluders and overlapping penumbrae.

- [x] **Compose geometric shadows with cloud shadows.**

  Preserve the distinction between geometric visibility and atmospheric
  transmittance.

  ```wgsl
  let solar_visibility =
      geometry_sun_visibility
      * cloud_sun_transmittance;

  let lunar_visibility =
      geometry_moon_visibility
      * cloud_moon_transmittance;
  ```

  Apply each visibility factor to its corresponding direct-light term.

  Avoid applying cloud attenuation again during final composition.

- [x] **Integrate with the existing world lighting model.**

  ```wgsl
  let ambient =
      ambient_light * ambient_visibility;

  let sunlight =
      sun_color
      * sun_intensity
      * sun_ndotl
      * solar_visibility;

  let moonlight =
      moon_color
      * moon_intensity
      * moon_ndotl
      * lunar_visibility;

  let diffuse =
      ambient
      + sunlight
      + moonlight
      + local_direct_light
      + indirect_light;

  let final_color =
      albedo_linear * diffuse + emission;
  ```

  Preserve independent local-light shadowing, emission and future
  indirect-lighting contributions.

  Maintain linear-space lighting calculations.

- [x] **Integrate directional shadows with water.**

  Reuse the visibility field for water illumination, including:

  - Solar specular highlights.
  - Lunar specular highlights.
  - Underwater floor illumination.
  - Sunlight-dependent caustics.
  - Foam lighting.

  Do not multiply the entire reflected sky or reflected object color
  by the receiver's direct-light visibility.

  Preserve the existing continuous water depth transitions, reflection
  behavior and refraction model.

### 5.5.9 — Alpha-tested hardware ray-traced shadows

The existing hardware implementation uses opaque box proxies.
Introduce more accurate geometry while preserving the current
ray-query infrastructure.

- [x] **Verify alpha-tested ray-query support.**

  Inspect the pinned Bevy, wgpu and shader compiler versions.

  Determine whether the selected backend supports:

  - Non-opaque triangle geometry.
  - Candidate intersection inspection.
  - Triangle barycentric coordinates.
  - Instance and primitive identification.
  - Explicit candidate intersection confirmation.
  - Texture sampling during ray-query traversal.

  Record unavailable capabilities before designing the production
  implementation.

- [x] **Introduce textured billboard geometry.**

  Represent suitable objects using vertical textured quads or crossed
  billboards positioned at their physical ground anchors.

  Reuse the original shadow masks, atlas coordinates and virtual
  dimensions.

  Evaluate crossed billboards for objects that must remain visible
  from multiple horizontal light directions.

  Avoid camera-facing geometry whose shadow orientation changes when
  the camera moves.

- [x] **Implement alpha-aware intersection evaluation.**

  Conceptual traversal algorithm:

  ```text
  Initialize a visibility ray toward the light.

  While candidate intersections remain:
      Read candidate instance and primitive identifiers.
      Retrieve triangle texture coordinates.
      Interpolate UVs using barycentric coordinates.
      Sample the corresponding sprite alpha mask.

      If alpha is below the cutoff:
          Ignore the candidate.
          Continue traversal.

      Otherwise:
          Confirm the candidate intersection.
          Mark the light source as occluded.
          Terminate traversal when supported.

  Return the resulting visibility.
  ```

  Ensure geometry requiring transparency evaluation is not marked
  as fully opaque in a way that bypasses candidate processing.

  Use explicit texture LOD or texel loads where shader-stage and
  non-uniform control-flow restrictions require them.

- [x] **Prevent self-intersection artifacts.**

  Apply a configurable ray-origin bias using consistent physical
  world units.

  Evaluate normal-based offsets, minimum ray distance and instance
  filtering where appropriate.

  Avoid excessive bias that produces detached shadows or light leaks.

- [x] **Evaluate limitations of billboard geometry.**

  Vertical billboard geometry can produce excessively thin shadows
  when aligned with the light direction and insufficient projected
  area under a nearly vertical sun.

  Compare against the projected silhouette baseline and the volumetric
  experiment described in the next section.

  Preserve the projected-shadow path as a functional fallback.

### 5.5.10 — Sprite-derived volumetric geometry

This phase is an advanced rendering experiment intended to improve
both hardware shadows and water reflections.

The generated geometry is invisible to conventional rasterization.
It represents an approximate physical volume associated with each
pixel-art object.

- [x] **Generate reusable volumetric object proxies.**

  Evaluate reconstructing simplified 3D geometry using:

  - Sprite alpha masks.
  - Object-specific virtual dimensions.
  - Ground pivots.
  - Configurable thickness.
  - Optional auxiliary height or depth maps.
  - Procedural geometric profiles.

  A single sprite does not provide sufficient information to reconstruct
  its complete physical volume uniquely.

  Use explicit artistic assumptions for hidden dimensions.

- [x] **Implement object-specific reconstruction strategies.**

  Suggested representations:

  | Object | Volumetric proxy |
  | --- | --- |
  | Tree | Narrow trunk and rounded canopy |
  | Bush | Low irregular ellipsoid |
  | Cactus | Alpha-derived extrusion with rounded thickness |
  | Rock | Irregular volume derived from footprint |
  | Wall | Continuous extruded boundary geometry |

  Generate different proxy variants when the corresponding visual
  assets have meaningfully different silhouettes.

- [x] **Evaluate voxel-based reconstruction.**

  Use a low-resolution occupancy grid during asset preprocessing.

  Example experimental dimensions:

  ```text
  Tree:   16 × 16 × 16
  Bush:   16 × 16 × 8
  Rock:   16 × 16 × 8
  Cactus: 16 × 8 × 16
  ```

  Interpret these dimensions as X/Y ground extent and Z height.

  Generate occupancy according to the selected reconstruction profile.

  For trees, separate trunk occupancy from canopy occupancy.
  For rocks, vary the occupied height according to distance from
  the footprint boundary or an auxiliary height map.

  Keep the reconstruction deterministic for each asset variant.

- [x] **Convert voxel occupancy into optimized ray-tracing meshes.**

  Generate geometry only for exposed voxel faces.

  Evaluate greedy meshing to merge adjacent compatible coplanar faces
  and reduce triangle count.

  Avoid generating a complete cube for each occupied voxel.

  Compare the resulting geometry against simpler low-poly proxies.
  Use the lowest-complexity representation that provides the desired
  visual improvement.

- [x] **Reuse GPU acceleration structures.**

  Build a reusable BLAS for each unique static proxy geometry.

  Instantiate the shared geometry through TLAS instances using
  object-specific world transforms.

  For example:

  ```text
  1 tree asset variant
      → 1 reusable proxy mesh
      → 1 reusable BLAS
      → N TLAS instances
  ```

  Update instance data when objects are added, removed, moved or
  modified.

  Changing celestial light direction must not require rebuilding
  static BLAS geometry.

  Respect the existing GPU resource lifetime and synchronization
  mechanisms.

- [x] **Share geometry between reflections and shadow queries.**

  Reuse the same physical scene representation for:

  - Hardware ray-traced directional shadows.
  - Hardware ray-traced water reflections.
  - Future local-light visibility queries.
  - Future occlusion experiments.

  Use compatible ray masks or object metadata when different effects
  require different caster eligibility.

  Keep reflection material information available for hit shading.

- [x] **Respect physical shadow behavior in hardware mode.**

  A ray-traced shadow naturally follows the actual geometry and light
  direction.

  The artistic length saturation used by projected shadows cannot be
  applied directly to physical ray intersections without changing their
  interpretation.

  Evaluate the following alternatives:

  - Reduced virtual caster heights.
  - Smooth low-elevation visibility attenuation.
  - A bounded shadow-query distance with a controlled fade.
  - An explicitly stylized minimum effective light elevation.

  Document any nonphysical adjustment and ensure consistency with
  visible lighting and reflections where relevant.

### 5.5.11 — Chunk boundaries and spatial stability

- [x] **Include offscreen shadow casters.**

  Expand caster collection beyond the visible viewport by the maximum
  supported projection distance, object footprint and filtering margin.

  Reuse the existing chunk streaming radius where sufficient.

  Ensure that objects immediately outside the camera bounds can cast
  shadows into the visible scene.

- [x] **Preserve negative-coordinate behavior.**

  Reuse the existing world-to-chunk coordinate conversion logic.

  Verify shadow generation across positive and negative world
  coordinates, including positions close to chunk boundaries.

- [x] **Maintain stable world-space sampling.**

  Align shadow texture origins with the logical world-pixel grid.

  Any camera-centered shadow target must preserve its exact
  world-to-texture mapping when the camera moves.

  Avoid reconstructing caster positions from screen coordinates.

- [x] **Handle asynchronous chunk loading.**

  Integrate shadow geometry and instance data with the same lifecycle
  used by terrain and surface objects.

  Avoid visible shadows from unloaded objects, missing shadows from
  newly loaded geometry and stale acceleration structure instances.

  Discard obsolete asynchronous results after world regeneration or
  configuration changes.

### 5.5.12 — Debug controls and visualization

Extend the existing F3 lighting panel with a dedicated shadow section.

- [x] **Expose shadow rendering modes.**

  Provide independently selectable modes:

  - Disabled.
  - Legacy capsule projection.
  - Sprite silhouette projection.
  - Hardware opaque boxes.
  - Hardware alpha-tested billboards.
  - Hardware volumetric proxies.

  Keep legacy modes temporarily available for regression comparisons.

  Clearly distinguish requested and effective rendering modes.

- [x] **Expose projection parameters.**

  Provide controls for:

  - Global virtual-height multiplier.
  - Maximum shadow-length multiplier.
  - Shadow opacity.
  - Ground-pivot adjustment.
  - Width and footprint scaling.
  - Horizon attenuation.
  - Minimum and maximum penumbra.
  - Alpha cutoff.
  - Contact shadow radius and strength.

- [x] **Expose object-specific overrides.**

  Allow selecting an object type and adjusting its shadow metadata
  independently from the global configuration.

  Reuse existing object inspection functionality where available.

  Parameter changes should update GPU uniforms or instance data without
  regenerating unrelated terrain.

- [x] **Add shadow diagnostic views.**

  Include individual visualization modes for:

  - Ground pivots.
  - Physical object footprints.
  - Projected silhouette masks.
  - Contact shadows.
  - Solar visibility.
  - Lunar visibility.
  - Cloud transmittance.
  - Combined directional visibility.
  - Virtual object heights.
  - Ray-tracing proxy geometry.
  - Hardware ray hit/miss results.

  Render optional anchor points, bounding boxes and light-direction
  vectors using Bevy Gizmos where compatible with the existing camera.

- [x] **Collect performance diagnostics.**

  Record the following metrics where supported:

  - Visible shadow casters.
  - Offscreen shadow casters.
  - Shadow draw calls.
  - Shadow texture resolution.
  - Shadow pass GPU time.
  - Contact shadow generation time.
  - Unique proxy meshes.
  - BLAS count.
  - TLAS instance count.
  - Total proxy triangle count.
  - Acceleration structure update time.
  - Ray queries per frame.
  - Estimated GPU resource memory.

  Distinguish measured metrics from estimates.

### 5.5.13 — Validation and benchmarking

- [x] **Validate ground anchoring.**

  Verify that every supported object maintains a stable ground-contact
  position throughout the complete celestial cycle.

  The mathematical projection of the pivot must remain fixed.

  Inspect the rendered result for visible gaps between the trunk,
  footprint and directional shadow.

- [x] **Validate silhouette diversity.**

  Place multiple tree variants, bushes, rocks and cacti near each other.

  Confirm that shadow silhouettes reflect meaningful differences in
  object geometry, proportions and height.

- [x] **Validate the complete day/night cycle.**

  Capture representative scenes at:

  - 05:30 — Dawn.
  - 06:30 — Early morning.
  - 09:00 — Morning.
  - 12:00 — Midday.
  - 15:00 — Afternoon.
  - 17:30 — Sunset.
  - 18:30 — Twilight.
  - 00:00 — Midnight.

  Inspect shadow length, orientation, anchoring, intensity and
  transitions between solar and lunar illumination.

  Record a continuous accelerated day/night cycle to identify temporal
  discontinuities that static screenshots may not reveal.

- [x] **Validate camera stability.**

  Freeze celestial time, cloud movement and other visual animations.

  Repeat the existing camera-alignment regression test by moving the
  camera across chunk boundaries.

  Compare overlapping world pixels after alignment.

  Investigate unexpected differences in directional visibility,
  contact shadows and static object silhouettes.

- [x] **Validate lighting composition.** Local light and emission were
  checked in the shader equation only. Live emitters arrive in Phase 7.

  Verify that:

  - Overlapping shadows do not produce excessive darkness.
  - Cloud shadows do not duplicate geometric shadow attenuation.
  - Contact shadows remain visible under diffuse lighting.
  - Local lights remain independent from solar shadow visibility.
  - Water highlights disappear appropriately under direct occlusion.
  - Emissive objects remain visible in shadowed regions.
  - The existing water appearance is preserved.

- [x] **Benchmark all available shadow modes.**

  Use the same world seed, camera route, viewport, logical resolution,
  time of day and visible chunk count.

  Compare:

  1. Shadows disabled.
  2. Legacy capsule shadows.
  3. Sprite silhouette shadows.
  4. Sprite silhouette shadows with contact shadows.
  5. Hardware opaque box shadows.
  6. Hardware alpha-tested shadows.
  7. Hardware volumetric shadows.

  Record median and p95 frame times, GPU pass timings, resource
  consumption and geometry preparation cost.

  Evaluate sparse terrain, dense forests, connected rock formations
  and water-heavy environments.

  Perform measurements using release builds with debug UI disabled.

### Phase 5.5 — Completion criteria

- [x] Object shadows are visibly connected to their ground anchors.
- [x] Different object types produce distinguishable shadow silhouettes.
- [x] Shadows remain proportional to the visual scale of the objects.
- [x] Sunrise and sunset do not produce excessively long or detached
      shadows.
- [x] Contact shadows provide a stable sense of physical grounding.
- [x] Shadow edges remain consistent with the pixel-art resolution.
- [x] Camera movement does not introduce shadow swimming or jitter.
- [x] Chunk loading and unloading preserve shadow continuity.
- [x] Solar, lunar, cloud and geometric visibility compose correctly.
- [x] Water responds coherently to the refined shadow implementation.
- [x] Improved hardware ray-tracing geometry has been evaluated and
      its limitations documented.
- [x] A visually acceptable projected-shadow fallback remains available.
- [x] Performance and visual comparisons have been recorded.

Select the default shadow rendering mode based on visual quality,
temporal stability and measured performance.

A successful compilation, the presence of hardware ray intersections
or the absence of rendering errors alone does not establish visual
acceptance.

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

### Shader ownership and light texture layout

`src/shaders/mod.rs` registers embedded WESL assets and assembles raw WGSL
compute sources. Terrain and water share `lighting.wesl`. Water surface and
ray queries share `water/waves.wesl`; keep it valid as a WGSL prefix.
Projected shadows use their own `shadows/` sources. The Vulkan compatibility
fixture stays under `tests/` so it can run independently.

Binding 7 is one row of RGBA32F texels. `lighting::upload` packs
the following half-open ranges:

| Texels | Contents |
| --- | --- |
| 0..5 | Ambient, sun and moon |
| 5..9 | Cloud parameters and display options |
| 9 | Shadow mapping and view |
| 10..12 | Horizon, local light view and zenith |
| 12 | Local light header |
| 13..101 | Eight local records, each with three light texels and eight blockers |
| 101..103 | GI mapping and options |

When changing local capacity or stride, update the WESL constants and run
`cargo test --locked shader_matches_light_texture_layout`. The test checks
the local header, stride and GI start against Rust. It cannot detect changes
to individual channels.

GI `prepare` runs after local light gathering. `domain_size` determines the
extent; `Targets::resize` rebinds both material types only on extent changes.
`prepare` decides when to replace the shared scene snapshot. `gi/scene.rs`
builds its contents from the reference fixture or world proxies. Blocker kind
selects diffuse reflectance independently of direct shadow radius.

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
- [x] Local lights and optional bloom can be demonstrated independently before adding the player.
- [x] The GI experiment distinguishes direct light, emitted radiance transport and indirect diffuse bounce, with verified results or a documented unresolved technical blocker.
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
