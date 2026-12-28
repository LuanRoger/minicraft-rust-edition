# Minicraft Rust Edition

An independent Rust and Bevy experiment in top-down procedural terrain.
Explore on foot, swim, gather resources and manage a small inventory.
See the [gameplay screenshots, replay and measurements](docs/benchmark/gameplay/README.md).
Look for tree groves, stairs down, and chests in abandoned villages. Stairs
and chests are surface landmarks for now.

[Compare the original and remastered scenes](docs/benchmark/remaster/README.md)
or [run the screenshot checks](docs/benchmark/remaster/README.md#reproduce-the-captures).

The player uses Minicraft+’s default Paul skin and swim graphics from the
bundled `skins.png` and `hud.png`. The inventory uses the supplied GUI
sheets and item sprites under `resources/assets/textures/`. See the upstream
[credits](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/Credits.md)
and [GPLv3 license](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/LICENSE).

## Run

Use stable Rust (1.97.1 or later) and the [Bevy Linux dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) on Linux.

```sh
cargo run --locked
cargo run --locked --features debug-tools
```

- **WASD** moves the player. The camera follows. Trees, cacti and rock block
  movement. Entering water automatically switches to slower swimming.
- Hold **Left Shift** to run. Rest on land to regain energy. Swimming with
  no energy or going hungry costs health. Apples restore food, energy and
  one heart. Fainting returns you to spawn with your inventory.
- Face a resource and hold **Space**. Gold corners mark a usable target;
  coral indicates a different tool. Start with **1** axe (trees and cacti),
  **2** pickaxe (rock), **3** apples. Gather flowers and ferns with an
  empty slot or either tool. Walk near drops to collect them. At zero
  durability, release and press **Space** to repair for 30 energy.
- **1–6** or a click selects a belt slot. **E** / **Tab** opens or closes
  the bag. Select with **WASD**, arrows or a click; **Enter** equips and
  closes. **M** starts a move; select the destination and press **M** again,
  **Enter**, or click to swap. **Esc** cancels. **Space** eats a selected
  apple. **Q** drops one item. The bag pauses player needs.
- Harvested tiles persist across streaming for this session. Changing
  generator settings starts a fresh world. Loose resources last three
  minutes of active play. After that, dropped tools return to the first
  free slot with their remaining durability.
- In `debug-tools`, use **F3 → Terrain → Enable free camera** for fast **WASD**
  scouting, and **Return to player** to follow the player again.
- The adaptive, integer-scaled pixel grid fills the window. Resizing changes
  the visible terrain area. Debug windows stay at window resolution.
- Water uses sky reflections by default. With `debug-tools`, choose **Off**,
  **Environment**, or **Hardware ray query** under **F7 → Water →
  Reflections**. Hardware mode traces nearby trees, rocks and banks at half
  resolution and falls back to environment reflections on unsupported devices.
- With `debug-tools` enabled, **F1** toggles Hardware, **F2** Performance,
  **F3** World inspector, **F4** Rendering, **F5** Log Console, **F7** Water
  and **F8** Particles. **F6** opens the Environment tab of the F3 inspector.
  **F8 → Particle capacity → Apply** changes the slot count and resets active particles.
  F4 shows the physical window and logical world sizes, HDR memory estimate
  and available CPU and GPU pass timings.
- Edit the seed, noise, warp or terrain thresholds, then click **Regenerate**.
  Thresholds are the lower bounds for each terrain type and must be ordered.
  Select **Elevation view** before regenerating to inspect the height field.
  **Vegetation density** ranges from 0 (bare ground) to 2 (increased density).
  **Chunk boundaries** toggles a live grid without regenerating the world.
  The **Preview** switches between terrain and elevation for the nearest
  3 × 3 chunks without applying draft settings.
  Changes last until you close the app.
- **F3 → Environment** lets you pause the world, advance one 60 Hz tick,
  start a test storm, compare neutral and graded HDR, and inspect luminance,
  bloom and out-of-range channels. Camera movement still works while paused.
- **F6 → Lighting · live** controls the solar clock. Scrub or select a
  preset to pause at that time. Adjust day length, playback speed, and
  the sun and moon orbits. Toggle ambient and directional light independently,
  or disable **Elevation normals** for flat shading. **Slope strength** sets
  how much the terrain's elevation affects light. Water uses the same clock
  and lighting while its animation continues independently.
  **Sprite normals** controls directional shading on vegetation and rocks.
  Compare **Lit**, **Albedo**, **Normals**, and **Height** on the terrain
  layer. Disabling sprite normals keeps physical heights for cloud shadows.
- **F6 → Weather, wind and surfaces** shows current conditions. Editing
  coverage, attenuation, wind speed, precipitation or humidity switches to
  manual targets. During normal play, skies, wind and rain change gradually
  as randomized fronts pass. **Start storm** runs one test front, then
  natural weather resumes. Use **Resume natural weather** to leave manual mode.
  Compare **Density** with **Solar transmittance**, or hide rain streaks to
  inspect impacts, wet ground, pools and mist. Sun shafts are experimental.
- **F6 → Shadows · live** enables or disables sprite silhouettes with contact shadows.
  Adjust pivots, height, reach, opacity and footprint per caster. Inspect solar,
  lunar, contact and combined visibility. F4 shows pass timings where supported.
- **F6 → Local lights and bloom** adjusts illumination, local occlusion and
  bloom independently. A small warm light follows the player after sunset.
  Disable local illumination to see the moonlight alone. Use **Local irradiance**
  and **Emission** to inspect each term.
- **F6 → Global illumination · experimental** defaults to **Direct only**.
  **One bounce** adds indirect light from local emissive sources when present.
  **Resolved** isolates the transport field. F4 shows compute timings on
  supported devices.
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
- **F8** controls GPU particle density, sprites, impacts and simulation
  stepping. Its sampled diagnostics report active particles, event overflow,
  CPU preparation and estimated GPU memory. **Sampled impacts** and
  **Sampled ripple field** draw the most recent readback.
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
- [Environment plan and visual checks](docs/environment.md)
- [Environment captures and performance](docs/benchmark/environment.md)
- [Lighting, materials and player rendering](docs/remaster.md)
- [Benchmarks](docs/benchmark/README.md)
