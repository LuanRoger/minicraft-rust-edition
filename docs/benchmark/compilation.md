# Compilation baseline

Keep the existing generator library and game binary. The measured edits
already reuse all third-party dependencies. A workspace split would not
prevent a changed generator or debug UI from causing the game to relink.
It might reduce code generation inside the game, but these measurements
do not establish a benefit large enough to justify new crate interfaces.

## Warm development builds

AMD Ryzen 7 5700X (8 cores / 16 threads), 15.5 GiB RAM, x86-64 Linux
7.3.8-4-omarchy, Rust and Cargo 1.100.1. This Rust toolchain uses its
bundled LLD by default on this target. Cargo dev profile
(`debug = 0`, default incremental compilation). Source snapshot:
`d1b6d3e` plus the rendering benchmarks and debug window changes.

Three wall-clock samples per edit. Each command ran once to warm the
build, then once with no edit. Each sample measured a change in an
isolated source copy using the same warm target directory. The original
content was restored and rebuilt between samples. Cargo JSON output
identified rebuilt targets using `compiler-artifact.fresh`. Ranges are
observed minima and maxima, not confidence intervals.

| Edit | Command | No-op | Median (range) | Targets rebuilt |
| --- | --- | ---: | ---: | --- |
| Generator default seed | `build --no-default-features --lib` | 0.085 s | 0.121 s (0.121–0.158) | Library |
| Generator default seed | `build --bin minicraft-rust-edition` | 0.189 s | 1.750 s (1.723–2.479) | Library and game |
| Embedded lighting shader | `build --bin minicraft-rust-edition` | 0.187 s | 1.605 s (1.573–1.621) | Game |
| Lighting window label | `build --features debug-tools --bin minicraft-rust-edition` | 0.212 s | 2.043 s (1.973–2.361) | Game |
| Lighting window label | `check --features debug-tools --bin minicraft-rust-edition` | 0.211 s | 0.465 s (0.463–0.528) | Game metadata |

All commands used `cargo`, `--locked --offline --message-format=json`,
and the same `--target-dir`. To repeat, use a disposable copy and time
the command before and after one of these edits. If a dependency rebuilds,
warm that configuration again before recording a sample.

- `src/world.rs`: change the default `seed: 42` to `seed: 43`.
- `src/shaders/lighting.wesl`: change `return mode == 1.0` to `return mode == 2.0`.
- `src/debug/lighting.rs`: change `Lighting · live` to `Lighting · debug`.

The shader test measures Rust rebuild and link latency caused by the
embedded input changing. It does not measure WESL compilation or pipeline
creation at runtime. `cargo check` skips executable code generation and
linking; it does not validate rendering behavior.

## Linker comparison

Retimed the debug label edit with `cargo rustc` and a wrapper around
`cc` for the final binary. The wrapper timed the linker driver and
selected GNU BFD 2.47 or LLD 23.1.5 using `-fuse-ld`. Both variants used
`-C linker-flavor=gcc -C linker-features=-lld` so Rust did not add its own
linker selection. Dependencies kept their original build configuration.

| Linker | Build median (range) | Link driver median (range) |
| --- | ---: | ---: |
| BFD | 13.682 s (13.604–14.178) | 12.625 s (12.545–13.090) |
| LLD | 2.004 s (1.982–2.040) | 0.965 s (0.950–0.966) |

The LLD build matches the ordinary build within the observed spread.
Linking accounts for roughly half of the LLD edit loop here. Keep the
toolchain default; an explicit repository-wide linker override would
add configuration without improving this setup.

## Where to focus

- **Generator iteration:** keep `--no-default-features` for generator work.
  It already isolates Bevy from the edit loop, with three transitive
  normal/build dependency packages versus 302 for the game and 329 with
  debug tools on this host.
- **Game iteration:** use `cargo check --locked --features debug-tools`
  for quick Rust feedback when a runnable build is unnecessary. Keep
  `cargo build` or `cargo run` for shader and UI behavior checks.
- **Shader iteration:** if shader edits become frequent, evaluate
  development-only asset reload while retaining embedded assets for normal
  builds. This directly addresses rebuilds caused by embedded source changes.
- **Cold builds and CI:** not timed here. If they become a concern, use
  `cargo build --locked --timings` with a fresh target directory per
  configuration to distinguish dependency compilation from project code.
  Dependency package counts alone do not identify the build critical path.
