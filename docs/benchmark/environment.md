# Environment rendering

Seed 42, camera `[-1384, 680]`. Left: starting worktree, including early weather
and HDR work. Right: updated renderer. Rows: dusk, midnight and storm at 45 s.
Each panel is the native 480 × 270 world image.

![Shoreline before and after at dusk, midnight and peak rain](environment.png)

## Reproduce

Run from the repository root on a fixed-size display at 100% UI scale with
ImageMagick 7 and GNU `timeout`. The script builds release with `debug-tools`.

```sh
bash scripts/environment.sh all
bash scripts/environment.sh bench shore storm
bash scripts/environment.sh bench night-moving night-moving-bounce mist shafts
```

Use `sun`, `color`, `storm`, `pan` or `lights` instead of `all` for a focused
check. `target/e0/` contains logical and window PNGs, per-scene logs and
timestamped benchmark directories. Repeat at each output size. Storm runs
use 5,400 weather ticks after a 10 s warm-up. Pause, single-step and replay
are available under F3 → Environment (F6).

## Frame cost

Ryzen 7 5700X, RTX 5060 8 GB, Vulkan 620.85.02, Bevy 0.20.1, isolated
Sway output, FIFO at 120 Hz. Radius 2 (25 resident chunks), environment
reflections, identical logical size at 1920 × 1080 (4×) and 3840 × 2160 (8×).
Three 90 s runs per row. Values are medians across runs, in milliseconds.
Triples are median / p95 / p99. Main-thread and GPU work overlap. Frame
interval includes presentation pacing.

| Output / scene | Version | Main CPU | GPU frame | Frame interval p99 |
|---|---|---|---|---:|
| 1080p shore | Before | 0.529 / 0.667 / 0.744 | 0.889 / 1.042 / 1.225 | 8.468 |
| 1080p shore | After | 0.583 / 0.783 / 0.976 | 0.959 / 1.276 / 1.544 | 8.551 |
| 1080p storm | Before | 0.521 / 0.670 / 0.836 | 0.895 / 1.193 / 1.436 | 8.505 |
| 1080p storm | After | 0.603 / 0.826 / 1.054 | 1.017 / 1.350 / 1.663 | 8.702 |
| 4K shore | Before | 0.532 / 0.684 / 0.806 | 1.069 / 1.286 / 1.546 | 8.656 |
| 4K shore | After | 0.628 / 0.879 / 1.084 | 1.225 / 1.586 / 1.810 | 8.747 |
| 4K storm | Before | 0.580 / 0.811 / 1.128 | 1.152 / 1.618 / 2.083 | 8.668 |
| 4K storm | After | 0.660 / 0.877 / 1.083 | 1.309 / 1.601 / 1.792 | 8.776 |

The largest median GPU increase was 0.157 ms. All four updated scenes
stayed below 16.67 ms at p99 on this machine. Updated 4K shore GPU medians
ranged from 1.189 to 1.324 ms; small differences are noisy. GPU timestamps
covered about 7,400–8,300 of roughly 10,800 frames per updated run.
Measurements precede final replay, diagnostics, overflow and fixture fixes.
Two logical RGBA16Float targets use 1.98 MiB before mips at either output
size. This excludes bloom, depth, presentation and driver allocations.

## Decisions and checks

- Single exploratory 1080p runs: moving lantern GPU median 0.979 ms,
  1.329 ms with bounce. Static night 0.967 ms, 0.973 ms with cached bounce,
  0.771 ms without bloom. Clear air / mist / scattering: 0.974 / 0.968 /
  0.989 ms. Hardware reflections: 1.000 ms at the shore. These runs do
  not establish repeatable per-pass costs. Bounce and scattering default off.
- Mist uses shared terrain corners and receiver height in the surface shader.
  Four optional visibility samples share the shadow texture. The light list
  is bounded to eight lights, three shadowed. Moving fireflies stay out of
  indirect transport. The moving-lantern experiment used a 288 × 224 field.
  The field collapses height into a single plane: a canopy and the ground
  beneath it cannot transmit light independently. Keep direct shadows for
  elevated objects.
- Cactus left/right luminance changed from 0.149/0.233 under eastern light
  to 0.273/0.130 under western light. Flat normals removed that difference.
  Contact darkened the base at all five tested angles.
- Eight frozen 53-pixel pan overlaps matched exactly. Storm captures at
  30/60/120 FPS matched at the same tick. Wetness matched after reload,
  reduced density and disabled particle drawing. The overflow test used
  262,144 slots.
- HDR retained values through 8.0. Identity grading matched bypass, noon
  threshold and clipping views were black, and UI swatches were unchanged.
  Native bloom sufficed without a separate bright-surface mask.
- Removing the lantern core preserved direct irradiance. Movement, blockers,
  bloom and bounce changed the image independently. Against the eight-direction
  reference (1,432 samples), mean absolute RGB errors were
  (0.00784, 0.00390, 0.00808) for emission and (0.00018, 0.00050, 0.00048)
  for bounce.

Both game modes were exercised for movement, zoom and resize. Debug checks
included regeneration, pause, stepping, replay and effect toggles. Hardware
without the optional GPU capabilities was unavailable for a live fallback test.
