# Controller and keyboard controls

Connect a controller before or during play. Press a button or move a stick to
switch prompts. A gameplay key switches back, including while a menu is open.
The game starts with keyboard prompts. One player controls the game at a time.

## World

| Action | Keyboard | Xbox | PlayStation |
|---|---|---|---|
| Move / face independently | WASD / arrows | Left / right stick | Left / right stick |
| Sprint | Left Shift | LT | L2 |
| Use, attack, shoot, place | Space | RT | R2 |
| Interact | R | A | Cross |
| Remove construction or restore bare soil | X | Right stick click | R3 |
| Open crafting | C | X | Square |
| Open inventory | E or Tab | Y | Triangle |
| Hotbar | 1–6 | LB / RB | L1 / R1 |
| Drop one | Q | D-pad down | D-pad down |
| Remove armor | U | Left stick click | L3 |
| Travel while standing on stairs | F | D-pad up | D-pad up |
| Zoom out / in | Minus / Equal | D-pad left / right | D-pad left / right |
| Reset zoom | 0 | View | Create / Share |
| Pause / resume | Esc outside menus | Menu | Options |

Face the target. **Use** swings the equipped tool, gathers resources, fires
the bow, eats, wears armor, places structures, tills,
waters, refills, shears, casts and reels. Hold for repeatable attacks and
gathering. Start with empty hands. Craft replacements when tools break.
**Interact** opens doors, storage and stations, rests at a bed, plants,
fertilizes, harvests and feeds animals. On the terminal stairs, select the
matching relic and interact to [call a guardian](../progression.md).
**Craft** shows hand and nearby recipes first, even when facing furniture.

## Menus

| Action | Keyboard | Xbox | PlayStation |
|---|---|---|---|
| Navigate | WASD or arrows | D-pad or left stick | D-pad or left stick |
| Select, confirm, craft or transfer a stack | Enter | A | Cross |
| Cancel move or close menu | Esc | B | Circle |
| Inventory: start move / place | M | X | Square |
| Inventory: use or equip / unequip armor | Space / U | RT / left stick click | R2 / L3 |
| Inventory: drop one | Q | LT | L2 |
| Inventory or storage: split / sort | H / T | Y / LB | Triangle / L1 |
| Storage: change side | Tab | RB | R1 |
| Storage: transfer one | Space | X | Square |
| Storage: deposit matching / all | G / V | RT / LT | R2 / L2 |
| Crafting: recipe / quantity | Up-down / left-right | Same | Same |
| Crafting: category / maximum batch | Tab / M | RB / Y | R1 / Triangle |

Pick a slot to close inventory with that item selected. When moving an item,
confirm places it; cancel leaves the source intact. Bulk deposits protect tools
and hotbar slots. Press B/Circle to close a controller menu. Pausing with a
controller preserves menu selection; resume with Menu, Options or Esc.

## Screenshots

Native Bevy captures from one replay with injected input. The inventory stayed
open while the replay switched from PlayStation to keyboard to Xbox.

| Screen | Keyboard | Xbox | PlayStation |
|---|---|---|---|
| World | [Keyboard](keyboard.png) | [Xbox](xbox.png) | [PlayStation](playstation.png) |
| Inventory | [Keyboard](keyboard-pack.png) | [Xbox](xbox-pack.png) | [PlayStation](playstation-pack.png) |
| Crafting | | [Xbox](xbox-craft.png) | [PlayStation](playstation-craft.png) |
| Storage | | [Xbox](xbox-storage.png) | [PlayStation](playstation-storage.png) |
| Pause | | | [PlayStation](pause.png) |

## Implementation notes

Movement, stairs and inventory previously read keys before streaming. World
actions and the other menus read them again afterward. Space, Tab and M all
had multiple meanings. The debug replays inject physical keys during
`PreUpdate`. [The input sampler](../../src/player/input.rs) runs once in
`Update` before both passes, using Bevy 0.20.1's `bevy_gilrs` feature and
`ButtonInput<Action>`. World, inventory, storage and crafting each enable
their own actions. Menu transitions consume the frame and clear held actions.
A fresh press is required to start attacking again. Pause uses Bevy virtual
time; the existing developer pause remains separate.

- **Movement:** radial deadzone 0.22, then linear magnitude up to unit speed.
  Full deflection preserves walking speed, including diagonals. Right stick
  uses 0.30 and four sectors with hysteresis near diagonals. Free-angle facing
  would disagree with the adjacent tile and four-way tool animation. Release
  aim to face movement, or keep the last direction when standing still.
- **Bindings:** RT/R2 leaves the aiming thumb free. R3 removes a
  structure without a modifier. D-pad up travels so a nearby chest or crop
  cannot compete with stairs. Bumpers cycle six slots. In menus, holding a
  direction repeats after 350 ms, then every 95 ms. Center the walking stick
  when opening a menu. The D-pad works immediately.
- **Device choice:** bound keyboard presses win simultaneous input. Among
  gamepads a button takes priority over stick movement, with ties favoring
  the current pad. Each pad has its own previous stick values. Small changes
  and releases to center do not steal focus. Disconnecting the active pad
  returns control to the keyboard until another pad is used.
- **Artwork:** the supplied [atlas](../../resources/assets/textures/gui/gamepad/)
  is decoded once. Action tags resolve through the binding table. The existing
  HUD draws 16×16 cells into cached panels with nearest sampling. No extra UI
  entities, per-frame texture loads or prompt strings are needed. The
  controller inventory describes world uses in words because its confirm
  button selects the slot there. No frame-time benchmark was run.

## Validation and limits

The tests inject connection and raw input events into Bevy, exercise stick
drift, analog magnitude, independently aimed sprinting, press/hold/release,
menu repeat, cancellation, pause, competing devices and reconnection. Pixel
tests compare rendered prompts to individual sprites in both families.
Existing gameplay tests exercise the shared actions, including fishing,
livestock, equipment, tool effects and storage transactions.

Reproduce the native replay in an empty output directory:

```sh
MINICRAFT_PLAY=gamepad MINICRAFT_CAPTURE=/tmp/minicraft-gamepad \
  cargo run --locked --features debug-tools
```

`gamepad-native`, `gamepad` and `gamepad-large` exercise 480×270, 1280×720
and 1920×1080. The replay injects named Bevy gamepads after native input,
seeds the inventory and positions the player at a plot and later at stairs.
It checks swapping, chest transfers, batch crafting, door placement and use,
farming, sprint displacement, bow ammunition and arrival on the Iron layer.
All three capture sizes passed. Keyboard replays also passed gathering,
construction, combat, farming and 60 transitions across all six layers.
The default game ran for a ten-second startup check. Formatting, locked builds
and all-target Clippy with warnings denied passed. Locked tests passed with
16 tests in the generator-only build, 164 in the default build and 171 with
debug tools. Each game configuration left 20 opt-in tests ignored.

Test machine: Linux, NVIDIA GeForce RTX 5060, Vulkan. **No physical Xbox or
PlayStation controller was tested.** Gilrs also detected a Keychron receiver
as an unmapped controller. Sony vendor ID `054c` or a recognizable Sony,
PlayStation, PS4/PS5, DualShock or DualSense name selects PlayStation art.
Unidentified pads use Xbox art. Virtual drivers, adapters and generic names
can hide the original family. Physical button mapping still depends on the
driver and Gilrs. Validate wired and wireless pads, trigger thresholds and
stick feel on hardware before tuning defaults. Rumble was deferred pending
hardware testing. There is no remapping UI.
