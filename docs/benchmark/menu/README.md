# Application menu verification

Native Vulkan captures on Linux, NVIDIA GeForce RTX 5060, driver 620.85.02,
AMD Ryzen 7 5700X. Captures use builds with `debug-tools`; the capture target
uses the normal renderer and player UI. The timing run uses an optimized build.
The controller replay injects Bevy gamepad state; it is not a physical
controller test.

## Screens

- [Title, 480×270](main-480.png), [1280×720](main.png), [1920×1080](main-1080.png)
- [New World](new-world.png), [replacement confirmation](confirmation.png),
  [measured loading](loading.png), [load error](load-error.png),
  [gameplay](gameplay.png)
- [Pause](pause.png), [Settings](settings.png), [How to Play](help.png),
  [Credits](credits.png), [pause settings](pause-settings.png),
  [pause help](pause-help.png)
- [Xbox](xbox-menu.png), [PlayStation](playstation-menu.png),
  [controller-only New World](xbox-new-world.png), [controller pause](xbox-pause.png)
- [Continue after executable restart](restart-continued.png)
- [Title-to-gameplay video](transition.mp4). This is a sampled native replay
  assembled at 15 fps; its playback duration is not a loading-time measurement.

The replay enters seed 42 with an empty inventory, visits nested pause menus,
saves, returns to title, continues, saves again, cancels a replacement prompt,
then confirms a new world. It checks that the unsaved new world has not changed
the original save and that an archive exists. It verifies one player, one
terrain camera, 25 resident chunks and stable actor, mesh and UI-node counts.
The restart replay runs a copied executable beside its own `settings.ron` and
`saves/world.ron`, and verifies persisted volume and Continue.

To reproduce in an empty directory:

```sh
MINICRAFT_PLAY=menu MINICRAFT_CAPTURE=/path/to/empty-dir \
  cargo run --locked --release --features debug-tools
```

Use `menu-native`, `menu-large`, or `menu-gamepad` for the other captures.
These debug-only replays isolate their saves from the executable's real saves.
The `menu-error` replay verifies that a corrupt save remains byte-for-byte
unchanged after the error returns to the title.

## Observations and limits

One isolated optimized `menu-bench` run at 1280×720 measured 120 steady frame
intervals per scene after 45 warmup frames. Both scenes used seed 42. Title:
median 1.476 ms, p95 2.087 ms, maximum 3.671 ms. Gameplay: median 1.193 ms,
p95 16.658 ms, maximum 16.676 ms. These are host frame intervals for an
offscreen capture target, not GPU timings or presentation latency; the
high gameplay tail is not independently attributed. One new-world load
reported 22.86 ms from entering Loading to Gameplay; this single warm run is
not a general loading-time guarantee. There is no pre-change baseline, so
these numbers do not establish a performance improvement.

In a separate optimized screenshot replay, title initially had 499 entities;
later title and gameplay samples had 500, including one player, one terrain
camera, 81 pooled actors, 158 meshes and nine UI nodes. Resident image and
terrain/water/floor material counts stayed at 143 and 25/25/25. Process RSS
rose from 604,236 KiB at the first title sample to 714,644 KiB after three
world entries. Audio sources rose from 10 to 12 during crossfades; their decoded
sample total reached about 140 MB. RSS includes allocator and driver effects,
is not GPU memory, and this short run cannot prove long-term memory stability.

## Settings Part II interim measurements

On 2027-01-02, the `menu-bench` replay above was run before and after the
interim audio and title-camera changes, using an optimized `debug-tools`
build, seed 42, 1280×720 offscreen output and the RTX 5060 / Ryzen 7 5700X
system described above. Each sample has 120 host frame intervals.

- Before: title median 1.128 ms, p95 1.309 ms; gameplay median 1.102 ms,
  p95 1.228 ms; loading 20.54 ms; process RSS 696,816 KiB.
- After: title median 16.666 ms, p95 16.706 ms; gameplay median 16.666 ms,
  p95 16.702 ms; loading 133.34 ms; process RSS 749,340 KiB.

The latter run was apparently presentation-paced while the first was not;
these single runs are not a reliable performance comparison. They do not
measure GPU time or GPU memory and did not compare presets.

## Settings Part II preset measurements

On 2027-01-02, `menu-quality-bench` used the same Linux/Vulkan RTX 5060,
driver 620.85.02 and Ryzen 7 5700X, with `--release --features debug-tools`.
Each run used seed 42, the spawn camera, zoom 0, 1280×720 offscreen output,
fixed 13:00 lighting and weather (rain 0.4), 45 warmup frames and 120 frame
intervals. The scene contains water, vegetation, shadows and rain. Each row
is one run; the host frame intervals include scheduling and presentation.
Camera CPU/GPU values are Bevy diagnostic spans, not total application or
GPU frame times. GPU samples were deduplicated by diagnostic timestamp.

| Preset | Host frame p50 / p95 / p99 ms | Camera CPU p50 / p95 / p99 ms | Camera GPU p50 / p95 / p99 ms | RSS KiB | Particle slots |
| --- | --- | --- | --- | ---: | ---: |
| Low | 16.668 / 16.728 / 16.748 | 0.199 / 0.237 / 0.273 | 0.261 / 0.285 / 0.290 | 675896 | 8192 |
| Medium | 16.666 / 16.728 / 16.755 | 0.241 / 0.279 / 0.298 | 0.384 / 0.835 / 0.898 | 745172 | 32768 |
| High | 1.229 / 1.573 / 2.720 | 0.232 / 0.280 / 0.305 | 0.337 / 0.356 / 0.377 | 700020 | 65536 |

Despite requesting VSync off, Low and Medium were presentation-paced while
High was not; host frame intervals and loading times are therefore not
directly comparable. Camera diagnostic samples numbered 120, 119 and 115.
High's water trace GPU span had p50/p95/p99 of 0.011/0.012/0.013 ms.
One GI bounce dispatch was recorded at 0.333 ms; the cached GI result was
reused, so that is not a per-frame percentile. GPU memory and total GPU frame
time were not reliably available. RSS includes allocator, audio and driver
state and is not GPU memory.

The shader-cache-disabled asynchronous run measured 896.78 ms for its first
world entry and 25.74/24.25 ms on two subsequent entries. A warm asynchronous
run measured 28.76/27.99/25.08 ms; these are individual observations, not
general loading guarantees. Shader cache disabling does not guarantee that all
OS and driver caches are cold. The first-world captures and full run output
were generated under `/tmp/opencode/minicraft-part2-async-{cold,warm}-20270102`.
Simulated missing ray-query and GI capabilities also completed repeated entry
under `/tmp/opencode/minicraft-part2-async-fallback-20270102`.

Two Low/Medium/High switches returned image counts to 143/143/145 and particle
capacities to 8192/32768/65536; the High reflection and GI targets disappeared
on Low and returned on High. One 480×270 run observed RSS of 567616, 582200
and 596204 KiB on the first cycle and 603924 KiB after the second High.
These short samples do not establish long-term memory stability.

Scripted keyboard and injected gamepad replays covered title and pause
settings, preset changes, world entry, Continue and Save & Exit. A copied
executable restarted with the saved audio, graphics and control preferences.
The `menu-music` replay observed the same `menu.mp3` instance through a
submenu and Loading, no more than two music instances, its removal after
the gameplay fade, and a new menu instance after Save & Exit. This checks
reported playback state, not what a person heard. The controller input was
injected, not a physical-controller test. Representative captures are under
`/tmp/opencode/minicraft-part2-verified-settings-20270102`,
`/tmp/opencode/minicraft-part2-verified-gamepad-20270102`, and
`/tmp/opencode/minicraft-part2-native-music-20270102`.

Reproduce in an empty directory by setting `MINICRAFT_PRESET` to `low`,
`medium` or `high`:

```sh
MINICRAFT_PLAY=menu-quality-bench MINICRAFT_PRESET=high \
  MINICRAFT_CAPTURE=/path/to/empty-dir cargo run --locked --release --features debug-tools
```
