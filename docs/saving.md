# Saving and continuing

The game loads its single saved world at startup. Press **Esc** on the keyboard
or **Menu/Options** on a gamepad to pause. Navigate with the arrow keys, WASD,
D-pad or left stick; confirm with **Enter** or **A/Cross**. **Save** keeps
playing; **Save and Quit** closes the game only after a successful save.
There is no autosave. Closing the window without saving loses changes since the
last save.

**New World** requires a second confirmation. Before resetting the session,
the game copies any primary and backup files into a new `archive-000001/`
directory (or the next available number) inside `saves/`. It does not remove
the originals; they remain the startup world until the new world is saved.
If archiving fails, the current session remains untouched. Archives are not
loaded automatically; keep them when copying or backing up your game.

## Location and recovery

Files are relative to the running executable, not the shell's working directory:

```text
minicraft-rust-edition
saves/
  world.ron
  world.ron.bak
  world.ron.tmp
  world.ron.bak.tmp
  archive-000001/
```

The directory is created on the first save. Moving the executable and `saves/`
together preserves the world on a compatible build. Debug and release builds
have separate directories; `cargo clean` can remove development saves. A
read-only installation must be moved somewhere writable; there is no fallback
to a user profile directory.

Each save is validated, written and synchronized to a temporary file, read
back and validated, then replaced in the same directory. The previous valid
primary becomes the backup; an invalid primary is never copied over a valid
backup. The game loads a valid backup if the primary is missing or corrupt.
On platforms other than Unix and Windows, replacing an existing file is
rejected rather than risking a non-atomic overwrite.
Unsupported schema or generation versions are reported rather than silently
replaced. If startup loading fails, saving is disabled for that session until
the player deliberately starts a new world and archives the existing files.
Errors are shown in the pause panel. Keep independent backups for valuable
worlds: filesystem and hardware failures can exceed these guarantees.

## What persists

The save contains generation settings and seed, the player and inventory,
equipment and durability, survival statistics, discovered recipes, Sky
victory, world edits across layers, construction, container contents,
farming and livestock state, drops and their ages, and world clock and
weather. Unmodified terrain is regenerated. Simulation does not progress
while the game is closed.

Ordinary wild creatures, active boss encounters, projectiles and visual
effects are transient. Saving during the Sky fight resets the encounter on
load; a completed victory remains completed. The Surface default spawn is the
current respawn point; beds do not change it.

## Compatibility and contributors

The file begins with a magic header, schema version **1**, generation version
**1**, and the writing game version, followed by RON. The schema describes
the data layout; the generation version describes how unmodified terrain is
reconstructed. A game version is informational, not a compatibility promise.
Incompatible schema or generator changes must increment the corresponding
version and be rejected or explicitly migrated; matching seeds alone do not
guarantee matching terrain across generator changes.

Gameplay systems should expose explicit persistent data, validation, snapshot
and restore functions. Add their fields to `src/save.rs`, validate all data
before applying it, reset transient state on restore, and cover round trips,
invalid input and repeated loads in tests. Do not serialize ECS entity IDs,
rendering resources, caches or transient effects. Keep existing archives and
old saves intact when evolving the format.
