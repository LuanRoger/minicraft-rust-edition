# Terrain presentation benchmarks

## Terrain presentation

These measurements describe the original fixed-size, letterboxed prototype.
The adaptive, full-window target subsequently replaced it; its rendering
cost has not yet been measured.

Measured on Linux, Ryzen 7 5700X, GeForce RTX 5060, NVIDIA 620.85.02
(Vulkan), `--release --features debug-tools`, seed 42 and default settings.
A temporary camera driver held the origin for 120 updates, then moved west
8 world pixels per update for 240 updates to (−1920, 0). Both runs used
a 1050 × 730 physical window, debug panels closed. The 480 × 270 target
occupied 960 × 540 at 2×. The camera path matches; visible area differs.

Bevy render diagnostics in microseconds, median [25th, 75th percentile]:

| Selected passes | Direct | Pixel grid |
|---|---:|---:|
| GPU opaque 2D | 12.03 [10.50, 12.29] | 5.89 [5.12, 5.89] |
| GPU transparent 2D (canvas) | — | 11.52 [10.50, 11.52] |
| GPU upscaling | 11.78 [11.52, 11.78] | 16.13 [15.87, 16.38] |
| GPU sum per update | 23.55 [22.27, 24.06] | 33.54 [33.02, 33.79] |
| CPU sum per update | 10.16 [9.12, 10.82] | 15.86 [14.27, 17.85] |

One run per mode. The probe summed both cameras' latest opaque and
upscaling entries under their shared diagnostic paths, plus the canvas
pass when present. Asynchronous readings may repeat. These are selected
pass durations, excluding presentation waits and unrelated work. The extra
target has 518,400 bytes of BGRA8 texels before driver overhead. At the time
direct rendering was the default. Captures at the start and end showed uniform
2 × 2 pixel blocks and matching static terrain in the central direct crop.
The same checks passed with a 2× window scale override.

The packed atlas went from 112 to 102 layers (28,672 to 26,112 RGBA
bytes), saving 2,560 bytes by replacing two nine-cell sand border sheets
with four cells each. The center cells were unused. On a 941 × 1030
surface, comparing baked and oriented captures at both endpoints after
pixel alignment showed differences only in animated water. The rock mask
uses 64 bytes of temporary row storage per worker and no new atlas layers.
The 256 possible neighborhoods match the previous quadrant rules. No
standalone speed improvement is claimed for tile selection.

F3 preview: 192 × 192 × 4 = 147,456 bytes (144 KiB) per pixel buffer,
excluding egui copies and GPU storage. A temporary release test drew the
nine loaded chunks centered at (−1, 0) 200 times per mode, including
allocation and drop, excluding egui submission. Median [quartiles] in µs:
terrain 19.89 [19.83, 20.00], elevation 91.22 [90.86, 92.01].
An unchanged view issues no preview texture update.
