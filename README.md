# Minicraft Rust Edition

An independent Rust and Bevy experiment in top-down procedural terrain.
The first milestone is an explorable surface with a free camera.

## Run

Use stable Rust (1.97.1 or later) and the [Bevy Linux dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) on Linux.

```sh
cargo run --locked
cargo run --locked --features debug-tools
```

- **WASD** pans the camera. Coordinates are in world pixels, with north positive.
- The adaptive, integer-scaled pixel grid fills the window. Resizing changes
  the visible terrain area. Debug windows stay at window resolution.
- Water uses sky reflections by default. With `debug-tools`, choose **Off**,
  **Environment**, or **Hardware ray query** under **F7 → Water →
  Reflections**. Hardware mode traces nearby trees, rocks and banks at half
  resolution and falls back to environment reflections on unsupported devices.
- With `debug-tools` enabled, **F1** toggles Hardware, **F2** Performance,
  **F3** Terrain Inspector, **F4** Rendering, **F5** Log Console, **F6** Lighting,
  and **F7** Water. F4 shows both the physical window size and the logical
  world render target. Windows can stay open together. Press the same key
  again or click the close button to close one.
- Edit the seed, noise, warp or terrain thresholds, then click **Regenerate**.
  Thresholds are the lower bounds for each terrain type and must be ordered.
  Select **Elevation view** before regenerating to inspect the height field.
  **Vegetation density** ranges from 0 (bare ground) to 2 (increased density).
  **Chunk boundaries** toggles a live grid without regenerating the world.
  The **Preview** switches between terrain and elevation for the nearest
  3 × 3 chunks without applying draft settings.
  Changes last until you close the app.
- **F6 → Lighting · live** controls the world clock. Scrub or select a
  preset to pause at that time. Adjust day length, playback speed, and
  the sun and moon orbits. Toggle ambient and directional light independently,
  or disable **Elevation normals** for flat shading. **Slope strength** sets
  how much the terrain's elevation affects light. Water uses the same clock
  and lighting while its animation continues independently.
  **Sprite normals** controls directional shading on vegetation and rocks.
  Compare **Lit**, **Albedo**, **Normals**, and **Height** on the terrain
  layer. Disabling sprite normals keeps physical heights for cloud shadows.
- **F6 → Clouds · live** controls cloud shadows, wind, altitude, shape,
  and solar and lunar attenuation. **Pause cloud motion** holds the cloud
  pattern independently of the world clock. Compare the raw cloud field
  with its projected shadow using **Density** and **Solar transmittance**.
- **F6 → Shadows · live** enables or disables sprite silhouettes with contact shadows.
  Adjust pivots, height, reach, opacity and footprint per caster. Inspect solar,
  lunar, contact and combined visibility. F4 shows pass timings where supported.
- **F6 → Local lights · live** controls the three emissive diamonds around
  the starting shoreline (seed 42). Set the clock to midnight to see the
  colors clearly. Toggle the demo, illumination, local occlusion and bloom
  separately. Use **Local irradiance** and **Emission** to inspect each term.
- **F6 → Global illumination · experimental** defaults to **Direct only**.
  Select **Emitted preview**, enable **Isolated reference scene**, then
  switch to **One bounce** to see light reflected by the colored walls.
  Disable the reference scene to apply the bounce to the world. **Resolved**
  isolates the transport field. F4 shows compute timings on supported devices.
- **F7 → Water** adjusts wave amplitude, speed, frequency, direction
  and lighting, plus foam width, intensity, pulse speed and coastal wave
  reach and strength without regenerating chunks. Tune RGB absorption and
  depth range, preview normals or disable highlights. Turn off
  **Animate atlas** and enable **Pause procedural motion** to freeze the
  water for camera checks. **Reset water** restores the defaults.
  Sun and moon drive water glints. **F6 → Lighting · live** adjusts night
  sky radiance; **F7 → Water** adjusts glint width and intensity.
  Toggle surface waves, foam, coastal crests, the underwater floor, refraction
  and procedural caustics independently. Turn off refraction and caustics to
  compare the original floor. Inspect the wet mask, depth, shore distance and
  normals.
  Select **Hardware ray query** to inspect the effective mode, proxy count,
  ray length, virtual view and hit mask.
  **F4** reports `water_trace`, `water_blas` and `water_tlas` timings.
- The console keeps the latest 512 events captured by Bevy's logger. Use the
  level menu and target filter to narrow the view. To capture more verbose
  logs, set `RUST_LOG` before launching (for example, `RUST_LOG=info,minicraft::terrain=debug`).
- The **F2** Memory section shows process RSS, its recent sampled peak, and
  CPU buffer sizes for loaded terrain and rendering data.

The optional [Minicraft+](https://github.com/MinicraftPlus/minicraft-plus-revived)
reference can be checked out with `git submodule update --init references/minicraft-plus`.
The default renderer embeds the supplied Minicraft+ terrain PNGs from
`resources/assets/textures/tile/` at compile time. Rebuild after editing them.
The reference checkout is optional for both building and running.

## Project documentation

- [Plan and milestones](docs/plan.md)
- [Terrain design and validation](docs/terrain.md)
- [Water rendering stages](docs/water.md)
- [Benchmarks](docs/benchmark/README.md)
