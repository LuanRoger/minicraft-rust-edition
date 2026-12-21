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
- **F3** toggles the terrain inspector in debug builds with `debug-tools` enabled.
- Edit the seed, noise, warp or terrain thresholds, then click **Regenerate**.
  Thresholds are the lower bounds for each terrain type and must be ordered.
  Select **Elevation view** before regenerating to inspect the height field.
  Changes last until you close the app.

The optional [Minicraft+](https://github.com/MinicraftPlus/minicraft-plus-revived)
reference can be checked out with `git submodule update --init references/minicraft-plus`.
The application draws its own terrain and needs neither the reference nor a local `resources/` copy.

## Phase 1 milestones

1. **Terrain preview (current):** deterministic generation, streamed chunks,
   pixel-aligned camera, shoreline highlights and optional inspector.
2. **Surface detail:** vegetation placement, richer transitions and boundary overlays.
3. **Diagnostics:** system information, frame history display and filtered log console.
4. **Measurements:** isolate generation benchmarks and document release results.

See [terrain design](docs/terrain.md) for the current limits and test procedure.
