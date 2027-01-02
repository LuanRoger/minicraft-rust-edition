# Audio

The game embeds its supplied recordings. Bevy's asset server decodes music on
demand; no external asset directory or network connection is required at run
time. Music uses the original stereo recordings at their original pitch.
Decoded tracks are released after playback; rapid requests share one in-flight
decode, and at most two music instances are retained for a transition.

## Soundtrack

The files are under `resources/assets/sound/musics/`.

| Layer | Tracks |
| --- | --- |
| Surface | `surface-home.mp3`, `surface-remember.mp3` |
| Sky | `sky.mp3` |
| Iron | `iron.mp3` |
| Gold | `gold.mp3` |
| Lava | `lava.mp3` |
| Dungeon | `dungeon.mp3` |

The title requests `surface-home.mp3` through the music channel. Entering a
world crossfades to the gameplay scheduler. For gameplay startup without a
title transition, the default initial delay is 5–15 seconds, followed by
60–180 seconds of silence between tracks. Music fades in over three seconds; layer changes fade
out over at most four seconds. If decoding takes longer, a transition can
include silence. Surface tracks alternate rather than immediately repeating.

## Supplied effects

The files are under `resources/assets/sound/fx/`. These ten WAV files are
byte-identical to the sound files in the bundled Minicraft+ reference at
commit `65420db46b8a32fdc81182d1eb7468e959051671`. See its
[credits](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/Credits.md)
and [GPLv3 license](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/LICENSE).
The original soundtrack was supplied separately for this project.

| Effect | Gameplay mapping |
| --- | --- |
| `bossdeath.wav` | Sky boss defeat |
| `confirm.wav` | Pause-menu confirmation, inventory open/close and successful storage transfer |
| `craft.wav` | Successful crafting and construction |
| `death.wav` | Player defeat |
| `explode.wav` | Explosion |
| `fuse.wav` | Creeper fuse, stopped when the fuse cancels or explodes |
| `monsterhurt.wav` | Creature damage, successful harvesting, mining, tilling, crop harvesting and structure removal |
| `pickup.wav` | Successful dropped-item collection |
| `playerhurt.wav` | Player damage |
| `select.wav` | Crafting, inventory, storage and pause-menu navigation |

Fishing, swimming, footsteps, weather, ambient loops and other events without
a suitable supplied recording remain silent.

## Mixer and debugger

The title and pause Settings screens persist master and music volume separately
from world saves; see [player settings](settings.md). Defaults are master 100%, music 65%, effects 80%, ambience 60%,
and interface 75%, with additional mix headroom. Volume and mute changes
affect active playback. No audio settings are written to a world save.

With `--features debug-tools`, **F10** opens Audio. It shows playback, asset
states, decoded music size, active effects and recent events. It also provides
track and sound audition, playback controls, automatic scheduling, mixer
controls, spatial range, cave reverb and timing defaults. These edits remain
runtime-only and do not rewrite player preferences. Manual music
audition disables automatic scheduling. The displayed backend status confirms
that Kira accepted playback, not that speakers are connected or audible.
Backend availability is checked at startup; device disconnection afterward
is not independently detected.

World sounds use the player's position, independent of camera zoom. Sounds
outside the configured radius are not started. World sounds stop on pause or
layer/reset transitions; interface sounds remain responsive. Cave reverb is
temporarily disabled during transitions and pause to prevent old-layer tails.
If an asset cannot decode it is skipped. If the audio backend cannot start,
gameplay continues silently without repeatedly queuing playback.

See [audio verification](benchmark/audio.md) for measurements and limitations.
