# Benchmarks

- [Application menus](menu/README.md): lifecycle replay, native captures, loading and resource observations.

- [Audio](audio/audio.md): native playback capture, soundtrack memory and limitations.

- [Survival progression](progression/README.md): empty start, six layers, Sky encounter, retry and combat footage.

- [Farming and renewable resources](farming/README.md): growth, animal ownership, native captures and performance.

- [Player motion](motion/README.md): equipped tools, footsteps, animated shadow masks and native timings.

- [Construction rendering and inventory](refinement/README.md): joins, terrain, shadows, larger bags, storage and native comparisons.

- [Crafting & Building](building/README.md): progression, construction, storage, lighting and keyboard replays.
- [Sky and Lava](sky-lava/README.md): cloud depth, convection, camera sweeps and a 500-transition memory replay.
- [World layers](layers/README.md): six environments, stair travel, resource lifetime and native frames.
- [First gathering trip](gameplay/README.md): gameplay replay, UI captures and rendering costs.
- [Creatures and combat](creatures/README.md): six-layer replay, density sweep, projected shadows and encounters.
- [Wildlife and survival](wildlife/README.md): real-time field comparisons, combat captures, AI inspector, lifecycle, destruction and performance.
- [Visual remaster](remaster/README.md): paired native screenshots, regression checks, frame timings and memory.
- [Terrain generation and memory](generation.md): Criterion, heap and in-game memory measurements.
- [Terrain presentation](presentation.md): historical direct and pixel-grid comparison.
- [Rendering workloads](rendering.md): chunk image construction, GI snapshot heap cost, and Vulkan uploads.
- [Compilation](compilation.md): warm rebuilds after generator, shader, and debug UI edits.
- [Water rendering](water.md): stage-by-stage timings and visual comparisons.
- [Environment](environment.md): daylight, weather replay, local lights, optional scattering and indirect light.
- [Lighting Phase 0](lighting.md): current renderer, reference scenes, camera route and GPU capabilities.
- [Particles Phase 0](particles.md): renderer compatibility, compute-to-indirect spike, and forest/water baselines.

The original Water Stage 0 record and historical captures were removed
in `199e855`. Retrieve the protocol with
`git show 76c6545:docs/experiments/water-baseline.md`.

The records describe the builds used at the time. For current launch commands
and controls, see the [project README](../../README.md#run).
