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
- With `debug-tools` enabled, **F1** toggles Hardware, **F2** Performance,
  **F3** the Terrain Inspector, **F4** Rendering, and **F5** the Log Console.
  The windows can stay open
  together. Press the same key again or click the window's close button to close it.
- Edit the seed, noise, warp or terrain thresholds, then click **Regenerate**.
  Thresholds are the lower bounds for each terrain type and must be ordered.
  Select **Elevation view** before regenerating to inspect the height field.
  **Vegetation density** ranges from 0 (bare ground) to 2 (increased density).
  **Chunk boundaries** toggles a live grid without regenerating the world.
  Changes last until you close the app.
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

## Phase 1 milestones

1. **Terrain preview:** deterministic generation, streamed chunks,
   pixel-aligned camera, connected terrain sprites, animated water and optional inspector.
2. **Surface detail:** seeded trees, ferns, flowers and cacti, layered
   shorelines, and a live chunk boundary overlay.
3. **Diagnostics:** hardware, frame and chunk generation history, render
   timings, and a filtered log console.
4. **Tests and benchmarks:** headless streaming and regeneration tests, plus
   [release baselines for terrain generation time and heap usage](docs/benchmarks.md).

See [terrain design](docs/terrain.md) for the current limits and test procedure.
