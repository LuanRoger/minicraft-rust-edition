# E0 — renderer baseline

Run `bash scripts/e0.sh` from the repository root with ImageMagick 7, GNU
timeout and a visible GPU window. Keep the window geometry constant. For a
single pair use `cargo run --locked --features debug-tools -- --particle-rain=1 --e0 shore full`.
Outputs in `target/e0/` are RGB PNGs (`logical` before presentation and
`window` after presentation) and per-run logs with device features and format flags.
These are display-encoded captures, not floating point radiance dumps.

Native 480×270 center crops, left to right: shore and canopy, negative
corner and night, solar visibility and contact.

![E0 reference scenes and shadow diagnostics](environment-e0.png)

## Replay

World and particle seeds 42, default terrain, world origin (0,0), orthographic
zoom 1. Each process starts with empty GPU state. Pause virtual time before
the first update (water frame 0), hold the sky at 09:00 except at midnight
in `night`, freeze clouds at initial offset, coverage 0.48 and wind speed 7.
After 25 chunks load, allow 60 frames for pipelines, request 120 fixed particle
steps at 60 Hz with rain rising from 0 by 0.5/s toward 1, then hold for ten
frames. `pan` omits bloom and particles and never advances simulation.
The second capture moves only the camera. GPU pipeline warmup is frame-based;
repeat on slow devices before trusting differences.

| Scene | Camera center in world pixels | Landmark |
|---|---:|---|
| shore | −1384, 680 | Cactus centered; surrounding 29×17 tiles contain one cactus, 17 trees, 209 grass and 168 water cells |
| canopy | 2376, 2904 | 51 trees in the same neighborhood size |
| night | 1720, −360 | Grass clearing; warm light at camera center, `move-light` shifts it 48 px east |
| negative | −1050, −1024 | Cross x = −1024 at a chunk corner |
| positive | 998, 1024 | Cross x = 1024 at a chunk corner |
| far-west / far-east | (B − 26, B) | B = ±999990 × 1024; repeat near the signed world limits |

`full` uses the default renderer plus rain and the night fixture. Hardware
reflection and experimental GI stay off. `shadow-mask` and `contact-mask`
select existing solar visibility and contact views. `hide-rain` suppresses
style 3 opacity while simulation continues; `no-rain` suppresses spawning.
`shore full` captures `hide-rain` in the same process without stepping.
`rain-coverage.png` is a binary image difference including postprocessing,
not raw drop alpha. Captures use direct slot order and rank impacts by
tick and source slot before allocating secondary particles. This avoids
atomic queue order changing alpha blends. The script compares a fresh
shoreline replay to the first capture. This check covers the reference
workload below queue capacity, not overflow or live indirect draws.

## Frame contract

Locked Bevy 0.20.1 / wgpu 30.0.2. `cargo tree --locked --features debug-tools
-e features -i NAME --depth 1` reports:

- Bevy: `async_executor`, `bevy_core_pipeline`, `bevy_gizmos_render`, `bevy_log`,
  `bevy_post_process`, `bevy_sprite_render`, `bevy_winit`, `multi_threaded`,
  `std`, `sysinfo_plugin`, `wayland`, `webgl2`, `x11`.
- wgpu: `dx12`, `fragile-send-sync-non-atomic-wasm`, `metal`, `vulkan`,
  `web`, `webgl`, `wgpu-core`, `wgsl`.

Reference adapter: NVIDIA RTX 5060, Vulkan, driver 620.85.02. BGRA8 sRGB,
RGBA16 float, RGBA8 linear and R8 linear support sampling, filtering, copies
and render attachments. All except BGRA8 sRGB support storage. Use exact
integer loads for packed IDs; keep scalar data linear and decode art once.

1. Floor camera (order −2, layer 2, SDR) renders submerged terrain into
   BGRA8 sRGB with four extra pixels on each side for refraction.
2. Terrain camera (−1, layer 0, HDR) draws the chunk meshes with atlas
   cutouts, depth, eight-frame water, shared virtual time, environment
   reflection, refraction, ripples and lighting. Particle compute uses
   wind, paged surface queries, bounded impact events and secondary effects;
   indirect particle drawing samples lights. Existing extraction uses chunk
   pages, light texels, shadow data and particle frame inputs.
3. World bloom (default strength 0.12) precedes Bevy 2D Linear tonemapping.
   Default exposure component fallback is Blender EV100 9.7; no authored
   grading or auto exposure. The RGBA16Float HDR intermediate resolves to a nearest
   BGRA8 sRGB canvas. Screen camera (0, layer 1, SDR) presents that sprite
   at integer scale, then debug egui. MSAA off on all three cameras.
4. Present: material transitions, contact, projected shadows, normals,
   day/night, cloud shade, wind for particles, rain impacts, local lights.
   Experimental: ray queries and indirect lighting. Missing: E1 multiscale
   variation, proximity AO, weather grades, shared storm timeline, canopy
   sway, persistent wetness/pools, fog and volumetric scattering.

World +X east, +Y north; image +Y down. One tile spans 16 logical pixels;
64 tiles span 1024. For even canvas extent `S`, raster position is
`S/2 + (world - round(camera)) * (1,-1)`. Pixel centers are `i + 0.5`.
Keep motion continuous until rasterization. Chunk meshes pivot at their
center; sprite shadow pivots use the midpoint of the lowest opaque row in
top-down 16×16 source coordinates with per-profile Y overrides. For signed
integer cells use `div_euclid(64)` and `rem_euclid(64)`; streaming floors
the floating quotient. Hash global cells independently of the view.
The continuous camera uses f64. At rasterization, subtract the nearest
125-chunk grid origin in integer pixels before conversion to f32. Global
chunk keys and emitter identities stay fixed. Rebase resident transforms,
blockers, cloud coordinates, particle pages, particles and ripples together.
125 chunks span whole surface and ripple rings. A round-trip unit test
checks a resident mesh across the origin switch. The pan captures cross
chunk boundaries inside each render region; they do not establish continuous
wave or wind phase across an origin switch.

## Frozen pan results

Reference window 941×1030 physical, integer scale 1, logical 942×1030,
floor 950×1038. Align column 61 of the first logical capture with column 8
of the second. Discard eight pixels around the overlap, leaving 873×1014.
Count a pixel once if any 8-bit RGB channel differs.

| Boundary | No particles or bloom | Frozen particles and bloom |
|---|---:|---:|
| −1024 | 0 | 0 |
| +1024 | 0 | 0 |
| −1,023,989,760 | 0 | 0 |
| +1,023,989,760 | 0 | 0 |

The deterministic gate passed on all four boundaries. This
tests the logical composite with environment reflections and cannot detect
changes hidden by quantization or occlusion.
