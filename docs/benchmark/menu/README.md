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
