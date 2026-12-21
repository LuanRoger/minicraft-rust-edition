# Phase 1.4 terrain generation baseline

The Criterion benchmark calls the same `world::generate` function as the game.
Run it with default features disabled to build only the generator:

```sh
CRITERION_HOME=target/criterion cargo bench --locked --no-default-features --bench generation -- --save-baseline phase-1-4
```

To compare a change on the same machine, use `--baseline phase-1-4` instead
of `--save-baseline phase-1-4`. The named baseline is stored locally under
`target/criterion/`.

## Workload

- Seed `42`, OpenSimplex2 fBm (frequency `0.021`, 4 octaves, lacunarity `2.0`,
  gain `0.5`) and OpenSimplex2 domain warp (frequency `0.012`, amplitude `12`).
- Terrain thresholds `[0.28, 0.40, 0.46, 0.80]`. Vegetation density is `1.0`
  unless explicitly disabled (`0.0`).
- Each 64 × 64 chunk samples 68 × 68 elevation values including padding.
  The 25-chunk case traverses `[-2, 2] × [-2, 2]` in row order, with 102,400
  interior tiles and 115,600 elevation samples per iteration.
- Timings include generator setup, allocation, terrain and plant placement,
  and dropping each chunk. The benchmark calls the generator serially;
  it excludes Bevy's worker pool, tile selection, rendering, GPU upload and egui.

## Baseline results

Measured December 21, 2026 on Linux `7.3.8-4-omarchy`, AMD Ryzen 7 5700X
(8 cores / 16 threads), 15.5 GiB RAM, governor `performance`. The process
was pinned to logical CPU 2 with `taskset -c 2`. Rust `1.100.1` on
`x86_64-unknown-linux-gnu`, Criterion `0.8.2`, optimized Cargo `bench`
profile with no custom `RUSTFLAGS`. Criterion used a 3-second warmup,
100 samples per case and a 95% confidence interval.

| Workload | Time per iteration (95% CI) | Estimated throughput |
|---|---:|---:|
| Origin chunk `(0, 0)` | 390.56 µs (390.00–391.11 µs) | 2,560 chunks/s |
| 25-chunk region, default | 11.007 ms (10.987–11.033 ms) | 2,271 chunks/s |
| Same region, vegetation disabled | 9.671 ms (9.605–9.755 ms) | 2,585 chunks/s |

The default region averaged about 440 µs per chunk across the traversal.
A repeat with unchanged generator code measured 392.91 µs, 10.961 ms,
and 10.124 ms respectively. The default cases were within 1% of the first
run; the case without vegetation varied by about 4.7%, so small differences
for that workload should be checked across multiple runs. These numbers do not
predict frame time or the latency of the parallel streamer.

## Generation heap usage

Run the allocator-instrumented benchmark separately from the timing benchmark:

```sh
cargo bench --locked --no-default-features --bench generation_memory
```

Dhat records allocation counts and requested heap bytes during each workload.
The inputs match the timing baseline; the retained region stores its 25 chunk
handles in a fixed-size array on the stack. Peak live bytes include temporary
allocations if present. Retained bytes are measured after generation but
before dropping the workload result. These figures exclude allocator metadata,
stack use, profiler overhead, Bevy, and GPU memory.

Measured on the same Linux x86-64 system and optimized Cargo `bench` profile:

| Workload | Allocations | Allocated bytes | Peak live bytes | Retained bytes | Live bytes after drop |
|---|---:|---:|---:|---:|---:|
| Origin, keep the chunk | 1 | 36,992 | 36,992 | 36,992 | 0 |
| 25 chunks, drop each before the next | 25 | 924,800 | 36,992 | 0 | 0 |
| 25 chunks, keep all | 25 | 924,800 | 924,800 | 924,800 | 0 |
| 25 chunks, keep all, vegetation disabled | 25 | 924,800 | 924,800 | 924,800 | 0 |

On this build each tile uses 8 bytes, including layout padding. A chunk
reserves 32 KiB for interior tiles and about 4.1 KiB for its two padding
rings. Vegetation state is stored inline, so disabling placement changes
generation time without shrinking the buffers.

## In-game memory

F2 reports Bevy's sampled process RSS and the highest RSS in its recent
history. The CPU buffer breakdown uses reserved capacity for currently loaded
world tiles, Bevy tile records, CPU copies of the packed per-chunk textures,
and the shared atlas and water frames. The breakdown is a subset of process
memory; it excludes pending tasks, allocator overhead, and GPU allocations.

At 25 loaded chunks the running debug build reported about **13.44 MiB**
of tracked CPU buffers: **0.88 MiB** world tiles, **9.38 MiB** render tile
records, **3.13 MiB** chunk texture backing, and **60 KiB** shared pixels.
If reducing retained CPU buffers becomes a priority, the render tile records
are the largest measured component.
