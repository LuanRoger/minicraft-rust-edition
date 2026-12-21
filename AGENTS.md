# Minicraft Rust Edition — Agent Guidelines

## Project purpose

Minicraft Rust Edition is an experimental 2D, top-down game development project written in Rust using Bevy. Its initial goal is to provide a playable technical demonstration and a platform for experimenting with modern game development techniques while preserving a retro pixel-art aesthetic.

Minicraft and Minicraft+ are references for the general genre, terrain-based world, and gameplay concepts. This is an independent implementation, not a line-by-line migration of the Java code or an official edition of either game.

The project is a tech demo first. Prioritize small, measurable experiments and a working foundation over a complete game, unnecessary abstractions, or premature optimization.

## Technical reference

Use the Minicraft+ repository as a local, read-only reference:

- Repository: https://github.com/MinicraftPlus/minicraft-plus-revived
- Reference path: `references/minicraft-plus/`
- Prefer a Git submodule pinned to a specific commit, initially from the upstream `main` branch.

To initialize the reference when it is not already present:

```sh
git submodule add https://github.com/MinicraftPlus/minicraft-plus-revived.git references/minicraft-plus
```

- Consult the reference to understand its concepts and technical decisions.
- Do not modify the reference repository or introduce it as a build or runtime dependency.
- Do not mechanically translate Java classes, methods, or architecture to Rust.
- Implement experiments independently using idiomatic Rust and Bevy.
- Do not require compatibility with the original game's seeds, generated worlds, saves, or protocols.
- Use original or appropriately authorized assets; do not reproduce existing game artwork, maps, characters, or other distinctive assets.
- Rust Anything is not part of the initial toolchain. Reconsider migration tools only if a future experiment specifically benefits from behavioral comparison.

## Core engineering principles

- Use Bevy as the game engine; do not build a custom engine.
- Prefer idiomatic Rust: explicit ownership, meaningful types, small APIs, and appropriate error handling.
- Use Bevy's ECS and plugins where they provide clear benefits.
- Keep procedural generation and world data independent of rendering and debug UI.
- Favor contiguous world data and chunk-oriented processing over an ECS entity for every tile unless an experiment demonstrates a benefit.
- Build the simplest working solution first, then measure and improve it.
- Use profiling and benchmarks to support performance decisions. Do not assume that Rust, parallelism, SIMD, or GPU execution is automatically faster.
- Prefer stable, compatible dependency versions; check Bevy's compatibility with its ecosystem crates before upgrading.
- Use English for source code, identifiers, comments, and project documentation.
- Keep experimental features modular enough to replace or compare implementations without rewriting unrelated systems.

## Suggested project organization

The following layout is a starting point. Adjust it as the code grows rather than creating empty modules or crates in advance.

```text
minicraft-rust-edition/
├── AGENTS.md
├── README.md
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── world/
│   │   ├── generation/
│   │   └── chunks/
│   ├── rendering/
│   ├── debug/
│   ├── player/          # Future phase
│   └── ui/              # Future game UI
├── assets/
│   └── shaders/
├── references/
│   └── minicraft-plus/
├── benches/
└── docs/
```

## Phase 1 — Project setup and world generation

### Objective

Produce an explorable, procedurally generated surface world with original pixel-art terrain, a freely movable camera, and development tools for observing and tuning generation.

A player character, combat, crafting, inventory, enemies, multiplayer, and world persistence are outside the first phase. The free camera is sufficient to exercise generation and rendering.

### Initial stack

| Dependency | Responsibility |
| --- | --- |
| `bevy` | Game engine, ECS, rendering, input, and task pools |
| `fastnoise-lite` | OpenSimplex2, fBm, and domain warping |
| `bevy_egui` | Development and debug UI only |
| `egui_plot` | Debug charts, when needed |
| `tracing` / `tracing-subscriber` | Structured logs and console integration |
| `criterion` | Reproducible generation benchmarks, when needed |
| `sysinfo` | Additional system metrics, when needed |

Use Bevy's task pools as the initial parallel execution mechanism. Consider Rayon only if measurements justify a separate data-parallel workload. Additional ecosystem crates, including `bevy-inspector-egui`, are optional rather than mandatory setup dependencies.

### World generation algorithm

Use OpenSimplex2 noise, fractal Brownian motion (fBm), and domain warping as the initial procedural generation approach.

The terrain generator must be deterministic for a given seed, global coordinate, and generation configuration, and must not depend on the order in which chunks are generated.

Pipeline:

1. Receive the world seed, chunk coordinates, and generation parameters.
2. Convert local tile coordinates into global world coordinates.
3. Apply domain warping to the sampling coordinates.
4. Sample OpenSimplex2 using fBm to generate a continuous elevation field.
5. Normalize the elevation field consistently using the configured noise range; do not normalize independently per chunk.
6. Classify terrain using configurable elevation thresholds.
7. Generate vegetation and surface objects according to terrain suitability and deterministic sampling. Evaluate Poisson disk sampling when minimum spacing is useful.
8. Resolve visual tile transitions (auto-tiling) using neighboring cells.
9. Return chunk data for rendering and subsequent experiments.

Temperature, moisture, and density fields can be added independently for biome and vegetation experiments. They are not required for the first renderable terrain.

### Initial generation parameters

These are provisional experiment defaults, not validated performance or visual targets.

| Parameter | Initial value |
| --- | --- |
| World representation | 2D tile grid |
| Chunk size | 64 × 64 tiles |
| Nominal tile size | 16 × 16 pixels |
| Base noise | OpenSimplex2 |
| Fractal method | fBm |
| Octaves | 4 |
| Lacunarity | 2.0 |
| Gain / persistence | 0.5 |
| Domain warping | Enabled, configurable strength and frequency |
| Generation backend | CPU |
| World topology | Prefer potentially unbounded generation on demand as an initial experiment; keep this configurable |

Choose noise frequency and warp amplitude through visual experiments. A bounded island mode can be introduced later if useful. No final world topology was fixed during planning.

Example terrain thresholds for a normalized elevation value:

| Elevation interval | Terrain |
| --- | --- |
| [0.00, 0.28) | Deep water |
| [0.28, 0.40) | Shallow water |
| [0.40, 0.46) | Sand |
| [0.46, 0.80) | Grass |
| [0.80, 1.00] | Rock |

These thresholds do not guarantee specific terrain coverage. Adjust them through inspection and tests.

### World data and chunk lifecycle

- Represent terrain and continuous elevation separately from visual sprite selection.
- Preserve elevation after terrain classification so future water-depth, surface-normal, lighting, and shoreline effects can reuse it.
- Add moisture or other fields only when used. Treat data layout (array of structs versus structure of arrays) as a measurable implementation choice.
- Expose a generator API that receives immutable inputs and returns owned chunk data without requiring Bevy's ECS or renderer.
- Derive deterministic random streams from the world seed, coordinates, and generation stage. Avoid a shared mutable RNG.
- Support signed global/chunk coordinates; handle negative coordinates consistently.
- Sample a sufficient neighbor margin for cross-chunk transitions. Object placement and terrain continuity must also remain consistent at chunk boundaries.
- Generate independent chunks off the frame-critical path using Bevy task pools. Apply completed results and update rendering through the appropriate Bevy systems.
- Bound pending tasks and loaded chunks; prioritize visible and nearby regions and discard stale results when seed or parameters change.
- Stream chunks around the camera and unload distant ones. Regenerate unmodified chunks deterministically when revisited.
- Keep world generation functionality available when debug tools are disabled.

### Initial rendering

- Use Bevy's 2D rendering pipeline and pixel-perfect presentation with nearest-neighbor filtering for pixel art.
- Keep the generated terrain separate from its rendering representation.
- Prefer texture atlases and batched or chunk-oriented tile rendering when useful; profile before introducing specialized GPU optimizations.
- Support smooth free-camera movement and map exploration while maintaining crisp pixel art.
- Provide recognizable water, sand, grass, rock, and optional vegetation using original or authorized visual assets.

## Debug tools

Egui is exclusively a development interface. Do not render the game's menus, inventory, HUD, or other player-facing UI with egui.

Implement the debug interface as a dedicated Bevy plugin. Use an optional Cargo feature named `debug-tools`, with optional debug-specific dependencies where practical. Running without this feature must not load the debug UI or require it for core game functionality.

```sh
cargo run --features debug-tools
```

Use F3 to toggle the interface. Ensure that keyboard and mouse input consumed by egui does not unintentionally control the game camera.

### Initial debug functionality

- FPS, frame time, and a bounded sample history.
- Basic hardware and system information.
- World seed, camera coordinates, and loaded, pending, and generated chunk counts.
- Chunk generation timings.
- Log console with level and target/module filters.
- Controls to regenerate the world and edit the noise parameters and terrain thresholds.
- Elevation-map visualization and optional chunk boundary overlay.

Apply configuration changes coherently and invalidate existing generation results when needed. Debug controls should operate on the same configuration used by the world generator, not a separate simulation.

### Diagnostics sources

Use Bevy's diagnostics infrastructure where applicable, including frame-time, system-information, entity-count, and render diagnostics, and expose values through the debug UI. Use additional system APIs only when needed.

Collect hardware metrics at sensible intervals rather than every frame. Bound metric histories and log buffers. Distinguish system-wide usage, application usage, and render-pass timings. Show unavailable hardware or GPU metrics as unavailable rather than inventing values.

Later debug panels can provide:

- CPU/GPU render-pass timings and supported pipeline statistics.
- ECS entity, component, and resource inspection.
- Additional world fields, biome maps, and vegetation density.
- Shader parameters, lighting controls, and texture previews.
- Benchmark comparisons and generation overlays.

The debug feature must be disableable during performance comparisons. GPU utilization, VRAM, and temperature depend on platform/API support and are optional future diagnostics.

## Validation

- Run `cargo fmt --check`, `cargo clippy`, and `cargo test` as appropriate.
- Check builds both with and without `debug-tools`.
- Test deterministic generation, independence from chunk generation order, adjacent-chunk continuity, negative coordinates, and parameter regeneration.
- Visually inspect the generated world by moving the camera across several chunk boundaries.
- Verify that debug controls, toggling, logs, and diagnostics work without interfering with camera input.
- Benchmark generation separately from rendering and debug UI. Record the seed, configuration, hardware, build profile, and relevant workload sizes.
- Compare performance in release builds before making optimization claims.
- Do not treat an unverified prototype or a compilation-only check as proof that interactive rendering works.

## Phase 1 completion criteria

- [ ] Initialize the Rust project with Bevy and the local reference.
- [ ] Configure the optional egui development plugin.
- [ ] Create a window, pixel-perfect camera, and basic terrain renderer.
- [ ] Implement deterministic, independently testable terrain generation.
- [ ] Generate and manage chunks around the camera.
- [ ] Render terrain and surface objects with seamless transitions.
- [ ] Navigate the generated world using a free camera.
- [ ] Inspect and edit generation parameters through debug tools.
- [ ] Measure and document generation performance.

## Future experiments

These are directions, not requirements for Phase 1:

1. **Character controller:** movement, directional animations, collisions, and camera tracking.
2. **Water rendering:** depth-based color, transparency, ripples, refraction, foam, and reflections; evaluate real ray tracing or ray-based shader techniques as an explicit experiment.
3. **Lighting and shadows:** dynamic illumination, surface normals derived from terrain or authored auxiliary maps, emissive materials, and dynamic shadows.
4. **Particles:** rain, dust, leaves, splashes, and GPU-based simulation where useful.
5. **Game UI:** original retro-inspired presentation with contemporary typography, animation, responsiveness, and interaction, independent of egui.
6. **Performance experiments:** alternative CPU generators, SIMD, multithreading strategies, WGSL compute shaders, rendering batching, and CPU/GPU comparisons.
7. **Gameplay expansion:** additional mechanics only after the technical foundation is ready and their scope has been explicitly chosen.

Keep future effects compatible with a pixel-art presentation while allowing the resolution or precision of lighting, water, and particles to be selected independently. Treat every advanced technique as an experiment with a measurable purpose and a working fallback when appropriate.

## Working conventions

- Keep changes focused on the current experiment.
- Document meaningful architectural decisions and benchmark results under `docs/` when they arise.
- Record assumptions and unresolved technical choices clearly.
- Prefer small working increments that can be compiled, run, inspected, and compared.
- Do not expand into a complete game or introduce heavyweight infrastructure without a concrete need.
