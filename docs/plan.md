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

## Next — terrain hardening and rendering

### 1.5 — Harden the current terrain pipeline

- [x] **CI:** Run formatting, Clippy, and tests for generator-only
  (`--no-default-features`), the default game, and `debug-tools`. Build both
  game configurations so CI also checks their application entry points.
- [x] **Generator input bounds:** Define and document supported seed and
  chunk-coordinate ranges. Handle unsupported inputs at the public API
  boundary and align F3 with the same limits. Test the edges for FastNoiseLite
  octave seed arithmetic, signed chunk-to-tile conversion, and neighbor
  samples. Distinguish arithmetic limits from visual precision limits.
- [x] **Render asset lifetime:** Keep the current packed chunk renderer.
  Exercise repeated streaming and regeneration with Bevy's asset lifecycle
  active. Check that chunk image and material counts settle after sustained
  travel and returning to the start, allowing for deferred frees. Track
  live asset counts separately from process RSS.

### 1.6 — Improve terrain presentation

| Technique | Decision and deliverable |
|---|---|
| [Tilemap Chunk](https://bevy.org/examples/2d-rendering/tilemap-chunk/) | **Already in use at the material level.** The example uses editable `TilemapChunkTileData`; our static chunks pack directly into images for Bevy's `TilemapChunkMaterial`. Keep the shared mesh and GPU-only chunk images, and verify cleanup in 1.5. Revisit editable tile records when terrain editing needs them and can justify their memory cost. |
| [Tilemap Chunk with Orientations](https://bevy.org/examples/2d-rendering/tilemap-chunk-orientation/) | **Use selectively.** Try Bevy's rotation and reflection flags with the packed tile path for symmetric transition pieces or direction-neutral texture variants. Preserve authored lighting and asymmetric shapes, especially rock highlights. Compare atlas size and inspect all used orientations for seams before replacing baked variants. |
| [Blob autotiling](https://www.boristhebrave.com/permanent/24/06/cr31/stagecast/wang/blob.html) | **Prototype for one terrain boundary first.** No dedicated example was found in Bevy's official index. Use an eight-neighbor mask (a diagonal counts only when both adjacent cardinal neighbors connect), then map it to the existing atlas quadrants where the art supports it. Compare concave corners, diagonal contacts, and chunk seams against the current rules. Keep layered rules for mixed terrain junctions; don't require a separate 47-tile sheet for every terrain pair. |
| [Pixel Grid Snapping](https://bevy.org/examples/2d-rendering/pixel-grid-snap/) | **Prototype against direct rendering.** Render terrain to a low-resolution target and present it at integer scale with nearest filtering; keep egui at window resolution. Define letterboxing and behavior for windows smaller than the target. Test moving across chunks, resizing, and HiDPI scaling; compare render-pass timings and retain the current path until the comparison is done. |
| [CPU Drawing](https://bevy.org/examples/2d-rendering/cpu-draw/) | **Use for diagnostics.** The example edits `Image` pixels from the CPU; we already build atlas and chunk image data on the CPU. Try a small, bounded F3 terrain/elevation preview built from loaded chunk data and refreshed only when the viewed data changes. Measure its buffer size and update cost. Keep the packed renderer for gameplay terrain rather than uploading full RGBA chunk images. |

Completed the 1.6 prototypes. The adaptive integer-scaled target is the
default; `--direct` selects the direct-rendering fallback. The packed path uses
oriented sand borders and rock blob masks. F3 includes a cached CPU preview.
See [terrain presentation](terrain.md#presentation) and the
[measurements](benchmarks.md#terrain-presentation).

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
