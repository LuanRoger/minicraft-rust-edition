# Water Stage 0: baseline and compatibility

## Rendering baseline

The gameplay renderer from `d58b04a` remains unchanged. The Bevy-independent
generator stores a semantic terrain class, continuous `f32` elevation and
optional plant per tile. Each 64 × 64 chunk has one deterministic neighbor
tile of padding, sampled in signed global coordinates. Deep and shallow water
are both wet; they occupy the first two bands below `settings.thresholds[1]`
(0.40 by default). Use that threshold and the stored elevation for depth;
the dark blue atlas tint is not a depth field.

Workers pack each 16 × 16 world-pixel tile into four 8 × 8 atlas quadrants.
Each chunk is a shared rectangle mesh with its own render-world-only packed
tile-data image and `TilemapChunkMaterial`. Both water classes connect.
Shoreline pieces use the neighbor halo and bake land into their opaque
quadrants. Deep water varies by tint; the shared atlas cycles eight surface
frames at 6 Hz. There is no separate underwater floor or water pass.
The 5 × 5 resident region and its regeneration/eviction are managed by
`streaming`. Stage 1 should derive water from the same chunk results and
follow the same lifecycle; wider shoreline effects will need a wider halo.

The terrain camera rounds world-pixel motion. By default it renders into an
adaptive, nearest-filtered target that a second camera presents at integer
scale, with egui on the window camera. At a 1050 × 730 physical surface the
target is 526 × 366 at 2×, with two physical pixels cropped in each axis.
`--direct` bypasses that target.

## Captures and timing protocol

[Water-heavy start](water-baseline/wet.png) · [Mostly-dry start](water-baseline/dry.png)

Linux 7.3.8-4-omarchy, Ryzen 7 5700X, GeForce RTX 5060, NVIDIA
620.85.02/Vulkan, Rust 1.100.1. Use seed 42 and the default settings and
streaming radius. Use a 1050 × 730 physical window with FIFO presentation and
default pixel-grid presentation. The coordinate convention is north-positive.

For each route, hold `(0, −300)` (water start) or `(0, 300)` (dry start) for
five seconds, then move due west at 480 world pixels/sec through `x = −3840`.
The probe used `round(−480 × clamp(real_elapsed − 5, 0, 8))` for the camera
X, before the streaming update. Capture the start after warmup and exclude
the capture and first 0.25 seconds of travel from the timing sample. Measure
`Time<Real>::delta` from elapsed 5.25 to 13 seconds (7.75 seconds per run).
The wet/dry names describe the starting views; both traversals stream varied
terrain. Report times in milliseconds. The profile is Cargo `--release`,
with debug UI closed for diagnostic runs.

| Release build | Route | Updates | Frame median (ms) | Frame p95 (ms) |
|---|---|---:|---:|---:|
| Default | Water start | 465 | 16.662 | 16.881 |
| Default | Dry start | 506 | 16.638 | 16.905 |
| `debug-tools` | Water start | 930 | 8.331 | 8.500 |
| `debug-tools` | Dry start | 930 | 8.332 | 8.510 |

One sequential run per row. The FIFO runs settled at different presentation
cadences (roughly 16.7 ms and 8.3 ms). These are paced update intervals, not
uncapped throughput; the difference is not a performance gain from enabling
debug tools. Match the observed cadence as well as the requested mode for
future frame-interval comparisons.

Selected Bevy pass durations in µs, median / p95 (`debug-tools`; 903 wet
and 909 dry diagnostic samples). Per diagnostic batch, repeated pass names
from the two cameras were summed and only new batches were counted.

| Pass | Wet CPU | Wet GPU | Dry CPU | Dry GPU |
|---|---:|---:|---:|---:|
| Opaque 2D | 7.01 / 10.49 | 6.40 / 16.38 | 6.68 / 9.61 | 5.89 / 22.02 |
| Transparent 2D (canvas) | 4.64 / 7.00 | 14.59 / 17.41 | 4.46 / 6.63 | 14.59 / 32.26 |
| Upscaling | 5.22 / 6.77 | 17.15 / 25.09 | 5.09 / 6.62 | 17.15 / 38.91 |

These timings exclude presentation waits, whole-frame GPU work, and texture
upload cost. Peak driver memory was not measured.

## Native ray-query compatibility

The game resolves Bevy 0.20.1, wgpu/wgpu-core/wgpu-hal 30.0.2 and Naga
30.0.2. The resolved wgpu features include `vulkan`, `wgsl` and `wgpu-core`
(also `dx12`, `metal`, `web`, `webgl` and `fragile-send-sync-non-atomic-wasm`
in Cargo's feature graph). No Solari, renderer replacement or dependency
upgrade was needed. The native windowed game selected the NVIDIA Vulkan
adapter above.

The isolated test forces Vulkan and calls Bevy's `initialize_renderer`
with `WgpuSettingsPriority::Functionality`, the same priority used by the
game's automatic renderer by default. That path starts with adapter-supported
features and enables the experimental feature gate. It reported
`EXPERIMENTAL_RAY_QUERY=true` on both the RTX 5060 adapter and its logical
device. The test submits through Bevy's queue on that device.

```sh
cargo test --locked --test water_ray_query -- --ignored --nocapture
```

The test builds a triangle BLAS and a one-instance TLAS, then dispatches one
hit ray and one miss ray through a WGSL compute shader using
`enable wgpu_ray_query;`. GPU readback returned red, distance `2.0`, object
ID `42` for the hit and blue with the miss sentinel for the second ray.
This is an explicit hardware test, excluded from headless CI; an unsupported
Vulkan device fails the capability assertion when run explicitly.
wgpu 30.0.2 documents ray queries as experimental and Vulkan-only.

**Decision:** Keep Bevy's existing renderer. Implement the later experiment
as a render-world compute pass on its device, checking the *device* feature
before creating ray-query shaders or acceleration structures. On unsupported
devices use the environment or off mode. Do not force the experimental
feature in `WgpuSettings.features`, which would make device creation fail
on an unsupported adapter. Only Linux/NVIDIA Vulkan and the isolated shader
path are validated; reflection composition, other adapters and backends
remain unverified.
