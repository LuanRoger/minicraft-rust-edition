# Project plan

The initial goal is an explorable procedural surface and a development
environment for testing world generation. The free camera is sufficient for
this phase. Gameplay, networking and persistence are outside its scope.

## Phase 1 — terrain technology demo

| Milestone | Delivered scope | Status |
|---|---|---|
| 1.1 Foundation | Rust, Bevy, pinned Minicraft+ reference, optional egui plugin, free camera, deterministic signed-coordinate terrain, asynchronous chunk streaming, connected terrain sprites and animated water | Complete |
| 1.2 Surface detail | Terrain-aware vegetation, cross-chunk spacing, layered shoreline transitions, density controls and chunk boundaries | Complete |
| 1.3 Diagnostics | F1 hardware, F2 performance and memory, F3 terrain and regeneration, F4 render timings, F5 filtered log console | Complete |
| 1.4 Tests and measurements | Generator and rendering tests, headless streaming tests, release CPU timings, heap measurements and documented comparisons | Complete |

The [terrain design](terrain.md) records the current generator, thresholds,
streaming limits and rendering path. [Benchmarks](benchmarks.md) includes
the initial baseline and follow-up optimization results.

## Possible later experiments

These directions have no assigned priority or delivery date. Choose an
experiment explicitly before expanding scope.

- **Character:** movement, directional animation, collisions and a following camera.
- **Water:** depth coloring, transparency, ripples, foam, refraction and
  reflections. Compare shader-based rays and hardware ray tracing where available.
- **Lighting:** normals derived from elevation or auxiliary maps, emissive
  materials, dynamic illumination and shadows.
- **Particles:** rain, dust, leaves and splashes; compare CPU and GPU simulation.
- **World generation:** bounded islands, optional climate fields and biomes,
  alternative spacing methods and additional surface objects.
- **Tools:** ECS inspection, field maps, shader controls, texture previews,
  pipeline statistics and platform-supported GPU diagnostics.
- **Performance:** profile larger workloads before choosing alternative CPU
  generators, SIMD, multithreading, WGSL compute or additional batching.
- **Game UI and gameplay:** player-facing retro UI independent of egui;
  scope inventory, crafting, combat, enemies, saves and multiplayer separately.

For visual experiments, preserve a pixel-art presentation, choose effect
resolution independently where useful and keep a working fallback.
