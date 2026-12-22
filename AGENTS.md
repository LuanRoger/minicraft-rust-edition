# Minicraft Rust Edition — implementation guide

This independent Rust and Bevy project explores top-down, pixel-art game
development. Keep experiments small enough to run, inspect and measure.
See [the project plan](docs/plan.md) for scope and milestones. Keep roadmap
updates there and implementation conventions here.

## Caveman skills

- Use `caveman` for concise responses while preserving technical details,
  clarity and the user's language. Return to normal style if the user asks;
  use clear, uncompressed wording for safety warnings and confirmations.
- Use `caveman-explore` for broad repository discovery; skip it when the
  relevant file or symbol is already known. Use `caveman-review` for code
  reviews and `caveman-commit` when writing a commit message.
- When delegation is available and appropriate, consult `cavecrew` for its
  investigator, builder and reviewer workflows. Follow the host's delegation
  and permission rules.
- Use `caveman-help` when asked for skill guidance. Use `caveman-compress`,
  Caveman Cloud and its setup, discovery, optimization or management skills
  only when requested; follow their consent and approval requirements.
- Load the applicable skill before using it, and preserve all project
  conventions and verification requirements below.

## Repository map

```text
Cargo.toml                 Cargo features, application and benchmark targets
src/
  lib.rs                   Generator-only library entry point
  world.rs                 Settings, terrain, plants, row storage and tile access
  world/
    generation.rs          Global sampling, elevation and chunk assembly
    vegetation.rs          Deterministic plant selection and spacing
    tests.rs               Generator invariants
  main.rs                  Application setup and free camera
  streaming.rs             Scheduling, eviction and application of worker results
  streaming/tests.rs       Headless Bevy lifecycle tests
  rendering.rs             Tile dimensions and shared atlas layout
  rendering/
    atlas.rs               Resource loading, shared mesh, materials and animation
    transitions.rs         Neighbor rules and packed chunk textures
    reflection.rs          Reflection settings and streamed scene snapshots
    reflection/gpu.rs      Acceleration structures and ray-query dispatch
    tests.rs               Sprite and transition checks
  debug.rs                 Optional debug plugin, shortcuts and history
  debug/                   Hardware, performance, memory, terrain, rendering, console
benches/                   Criterion timings and isolated heap measurements
resources/                 Supplied resource pack; tile PNGs embedded at build time
references/minicraft-plus/ Read-only Git submodule
docs/                      Plan, terrain design and benchmark records
```

## Engineering conventions

- Use English for identifiers, comments and documentation. Favor explicit
  ownership, small APIs, clear error handling and idiomatic Rust.
- Use Bevy's systems, plugins, task pools and renderer. Introduce a new
  dependency or abstraction for a concrete need; verify ecosystem compatibility.
  Enable only the features used by the relevant target.
- Keep `world` independent of Bevy, egui and assets. `--no-default-features`
  must build the generator and its benchmarks. Keep `game` enabled by default.
- Treat [Minicraft+](https://github.com/MinicraftPlus/minicraft-plus-revived)
  as a concept reference. Initialize with
  `git submodule update --init references/minicraft-plus` when needed. Leave
  its files and pin alone. Keep builds and runtime independent of the checkout.
  Implement behavior independently; avoid mechanical translations and assumptions
  about upstream seeds, saves, maps or protocols. Use original or authorized
  assets and retain attribution and licensing information.

## Generation, streaming and rendering

- Derive results from immutable settings, seed, signed global coordinates and
  generation stage. Avoid shared mutable RNGs and per-chunk normalization.
  Test negative coordinates, reordered generation and overlapping margins.
- Preserve continuous elevation and semantic terrain independently of sprite
  selection. Use contiguous chunk data; avoid per-tile ECS entities. Sample
  sufficient neighbors for placement rules, corners and seamless transitions.
- Bound active tasks and resident chunks. Prioritize nearby work, keep expensive
  processing off the frame thread and discard invalidated results before use.
  Apply configuration changes together and make revisits deterministic.
- Keep pixel artwork crisp with nearest sampling and pixel-aligned presentation.
  Share meshes and textures where practical. Retain CPU data only when needed.
  Static tile textures are uploaded once; rebuild affected chunk images from
  world data if their content changes. Keep dynamic shared resources editable.
- Prefer existing Bevy concurrency. Require comparable measurements before
  adding new pools, SIMD, GPU compute or specialized rendering paths.

## Development tools

- Keep egui and development instrumentation behind `debug-tools`. Reserve
  egui for developer controls. Keep player-facing UI separate and prevent
  input consumed by egui from also controlling the camera.
- Use the real generator settings in the inspector. Prefer Bevy diagnostics,
  sensible sampling intervals and bounded histories. Label unavailable metrics
  and distinguish subsystem estimates, process usage and GPU measurements.

## Verification

```sh
cargo fmt --check
for features in '--no-default-features' '' '--features debug-tools'; do
    cargo clippy --locked --all-targets $features -- -D warnings
    cargo test --locked $features
done
```

Build and run both game modes for changes affecting rendering or input.
Inspect chunk crossings, regeneration and debug interaction as relevant.
Report any unverified behavior explicitly.

For performance work, record the baseline first, change one factor at a time
where possible, and compare optimized builds with equivalent inputs. Keep
allocation instrumentation separate from time measurements. Record hardware,
profile, seeds, data sizes, uncertainty and limitations in
[docs/benchmark/](docs/benchmark/README.md). Document meaningful design changes
in [docs/terrain.md](docs/terrain.md) or a focused design note.
