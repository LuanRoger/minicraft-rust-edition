# Audio verification

## Native replay

On 2027-01-01, a debug-tools build ran on Linux, AMD Ryzen 7 5700X,
15.5 GiB RAM, NVIDIA RTX 5060 and Vulkan. `MINICRAFT_PLAY=audio` exercised
manual music and sound audition, pause/resume, a Surface-to-Iron transition,
rapid Gold/Lava/Dungeon changes, F10 and stop-all. Two auditioned sound
effects overlapped. The replay changes the normal layer configuration
directly; it does not verify stair interaction. Music instances stayed at or
below two.
The [F10 capture](audio-debug.png) shows Dungeon playback and the mixer.
During the Surface-to-Iron crossfade, Surface was stopping while Iron was
playing. The next silence was 80.6 seconds after manual audition and 103.2
seconds after Iron started.

Audio was routed to a dedicated PipeWire null sink and recorded from its
monitor at 48 kHz stereo. The captured signal peaked at **−3.9 dBFS**.
While master volume was zero and music remained playing, a 0.7-second
window contained 67,200 zero-valued floating-point samples.
This demonstrates output beyond asset loading, but it was not listened to
through speakers or headphones; subjective balance, reverb and latency
remain unverified. The local temporary recording is
`/tmp/opencode/minicraft-audio.XD8UsO/output6.wav`; it is not a project asset.

With music muted, the same effect was auditioned 32 pixels to the left,
32 pixels to the right, and 160 pixels to the left. One-second windows,
downsampled to 4 kHz, measured left/right RMS of `0.038129 / 0.0`,
`0.0 / 0.038134`, and `0.000383 / 0.0`, respectively. The far-left
signal was 39.97 dB below the near-left signal. These measurements exercise
actual Kira spatial playback, not camera coordinates.

An additional native replay used an unavailable ALSA device. Kira logged one
initialization warning, gameplay continued, and repeatedly submitted gameplay
events did not accumulate. The default, non-debug game also ran for eight
seconds with that unavailable device before the test timeout stopped it.

| Replay point | Music instances | Decoded audio assets | Process RSS |
| --- | ---: | ---: | ---: |
| Before audio plugin | — | — | 305,248 KiB |
| After audio plugin | — | — | 312,980 KiB |
| Initialized, before music | 0 | 2.00 MiB | 535,024 KiB |
| Surface playing | 1 | 67.92 MiB | 764,784 KiB |
| Iron transition | 2 | 122.85 MiB | 1,007,880 KiB |
| After rapid transitions | 2 | 122.85 MiB | 1,059,600 KiB |
| After stop-all | 0 | 2.00 MiB | 961,192 KiB |

Decoded asset totals include the ten effects; the 180-second Surface track
contributes 65.92 MiB. The asset total returned to the effects-only baseline,
but process RSS did not. RSS includes rendering, world streaming, the
allocator and driver memory, so this run does not establish that the process
returns freed memory to the operating system or prove a long-duration memory
plateau. These are single observations, not statistical benchmarks.

The MP3 decoder logged `skipped 44 bytes of junk at 0` for these supplied
files; decoding and playback proceeded. No audio files were modified.

To repeat the native replay with an isolated save directory, copy a
`--features debug-tools` binary into a new temporary directory and run:

```sh
MINICRAFT_CAPTURE=/path/to/empty/capture MINICRAFT_PLAY=audio /path/to/temp/game
```

Capture the output from an isolated audio sink separately. The replay prints
instance counts, decoded asset bytes and Linux RSS. Output routing and audio
capture depend on the host. Do not change the desktop's default sink merely
to run this check.

## Automated verification

`cargo fmt --check` passed. Locked builds, all-target Clippy with warnings
denied, and tests passed for `--no-default-features`, default features, and
`--features debug-tools`. The default and debug test runs each ignored 21
opt-in benchmark or native GPU tests.

## Coverage limits

Automated tests cover layer mapping, non-repetition, failed-track selection,
delay bounds, mixer silence and muting, spatial levels and panning,
position/priority ordering, bounded history, pause and reset cleanup,
unavailable-output event cleanup, and coalescing rapid music requests.
Physical speaker playback, long-duration memory soak, measured crossfade
quality, an entire 60–180-second silence interval, and a full gameplay tour
of every mapped effect have not been established by this run.
