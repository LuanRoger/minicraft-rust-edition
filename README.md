# Minicraft Rust Edition

An independent Rust and Bevy experiment in top-down procedural terrain.
The first milestone is an explorable surface with a free camera.

## Run

Use stable Rust (1.97.1 or later) and the [Bevy Linux dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) on Linux.

```sh
cargo run --locked
cargo run --locked -- --direct
cargo run --locked --features debug-tools
cargo run --locked --release --features debug-tools -- --ray-query
```

- **WASD** pans the camera. Coordinates are in world pixels, with north positive.
- Pixel-grid rendering is the default: its adaptive, integer-scaled view fills
  the window, with the visible terrain area changing as the window resizes.
  Append `-- --direct` to either build to use direct rendering instead. Debug
  windows stay at window resolution.
- Water uses sky reflections by default. `--ray-query` requests experimental
  hardware reflections of nearby trees, rocks and banks. It needs native
  Vulkan ray queries and falls back to the sky on unsupported devices.
  `--no-reflections` disables reflections. Both switches also work without
  `debug-tools`.
- With `debug-tools` enabled, **F1** toggles Hardware, **F2** Performance,
  **F3** the Terrain Inspector, **F4** Rendering, and **F5** the Log Console.
  The windows can stay open
  together. Press the same key again or click the window's close button to close it.
- Edit the seed, noise, warp or terrain thresholds, then click **Regenerate**.
  Thresholds are the lower bounds for each terrain type and must be ordered.
  Select **Elevation view** before regenerating to inspect the height field.
  **Vegetation density** ranges from 0 (bare ground) to 2 (increased density).
  **Chunk boundaries** toggles a live grid without regenerating the world.
  The **Preview** switches between terrain and elevation for the nearest
  3 × 3 chunks without applying draft settings.
  Changes last until you close the app.
- **F3 → Water · live** adjusts wave amplitude, speed, frequency, direction
  and lighting, plus foam width, intensity, pulse speed and coastal wave
  reach and strength without regenerating chunks. Choose smooth animation or a
  stepped 12 or 24 Hz look. Tune RGB absorption and depth range, compare
  original depth bands, preview normals or disable highlights. Turn off
  **Animate atlas** and enable **Pause procedural motion** to freeze the
  water for camera checks. **Reset water** restores the defaults.
  Toggle surface waves, foam, coastal crests, the underwater floor, refraction
  and procedural caustics independently. Turn off refraction and caustics to
  compare the original floor. Inspect the wet mask, depth, shore distance and
  normals. **Glint glow** is an optional water-only effect, off by default.
  Select **Hardware ray query** to inspect the effective mode, proxy count,
  full/half/quarter resolution, ray length, virtual view and hit mask.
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
- [Generation time and memory measurements](docs/benchmarks.md)
