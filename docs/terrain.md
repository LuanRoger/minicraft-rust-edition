# Terrain preview

`src/world.rs` takes immutable settings and signed chunk coordinates. A chunk
contains 64 × 64 tiles plus a one-tile margin on every side. Each tile stores
elevation and terrain. Adjacent chunks sample the same global coordinates in
their overlapping margins, so a shoreline can be drawn before its neighbor loads.

The default seed is 42. OpenSimplex2 domain warping at frequency 0.012 and
amplitude 12 precedes four octaves of OpenSimplex2 fBm at frequency 0.021,
lacunarity 2 and gain 0.5. The fixed mapping `(noise + 1) / 2` is clamped to
the unit interval. These settings are provisional.

`src/main.rs` keeps a 5 × 5 region around the camera, scheduling up to four
tasks in order of distance to chunk centers. Each worker generates the data
and prepares a texture. The main thread retains the data and spawns one sprite
per chunk. Regeneration drops pending handles and removes loaded chunks.
The inspector's generation time excludes texture creation, task scheduling
and GPU upload. The generated count is cumulative for the session.

`src/rendering.rs` draws each tile at 8 × 8 texels, scaled to 16 × 16 world
pixels with nearest sampling. The camera retains fractional motion and rounds
its displayed position. Very wide views over 4096 pixels may show the edge of
the loaded region. Floating-point precision limits travel far from the origin.

## Validation

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features debug-tools -- -D warnings
cargo test --locked
cargo test --locked --features debug-tools
```

For an interactive check, cross the origin and several 1024-pixel boundaries
in both directions. Return to the starting area and compare shorelines.
Check that the loaded count settles at 25. Toggle F3, edit the seed with the
keyboard, and confirm the camera stays still while typing. Regenerate while
moving and verify that switching back to the original settings restores the
same terrain.
