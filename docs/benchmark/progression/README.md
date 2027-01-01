# Bosses & Progression revision

[Survival guide](../../progression.md) · [Native gameplay recording, 9.9 s](sky.mp4)

## Design and assets

- **Preserved:** empty inventory, hand gathering, early tools, durability and
  replacement costs, ore tiers, loot restrictions and session chests. The
  20-heart and 20-energy HUD, stamina, hunger, animals, day length, weather,
  lighting, torches, collision, farming, construction and input bindings retain
  their existing rules.
- **Removed:** Daykite, Kilnback, the guardian texture, Ember Core and Dawn
  Prism items and recipes, stair rituals, seals, cleared courts, attack overlays,
  permanent sprint bonus and the old milestone chain. Those additions came
  from `f82bc7a`. The underlying item textures predate them and remain intact.
- **Reference:** reviewed [Minicraft+ at 65420db](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671),
  particularly `Level`, `AirWizard`, `SummonItem`, `Renderer`, `Mob` and
  `TextParticle`. The reference supplies a first encounter in Sky and a
  separate way to summon again. Here the first encounter is automatic,
  retries are free and victory ends the encounter for the session. There is
  no approved repeat item or reward. No reference files are loaded at runtime.
- **Encounter:** any Surface up stair works immediately. One idle wizard
  appears on loaded Sky terrain. It engages within four tiles or on taking
  damage, flies into sword range and pauses to fire single ordinary hostile
  arrows. The interval shortens continuously as health falls. The original
  Rust Sky health budget of 144 remains. Ordinary mobs stay active. Retreat
  beyond the normal creature simulation distance resets health and removes
  boss shots. Unloading the site, leaving Sky or dying clears the encounter.
  Only `sky_defeated` survives victory; no save format was introduced.
- **Presentation:** `resources/assets/textures/entity/air_wizard.png` supplies
  the first row of four 16×16 poses, with normal mirroring, hit flash,
  lighting and shadow masks. `resources/assets/textures/gui/hud.png` supplies
  the 88×8 empty and filled strips at y=32 and 40. The HUD clips the fill
  inside the caps, centers it above combat and hides it outside engagement
  and in menus. `resources/assets/textures/gui/font.png` supplies the same
  shaded glyphs as HUD text. Red numbers with a one-pixel shadow float for
  0.55 s with a cap of 12 hits. The inventory counter stays in inventory.
  Travel, equipment and interaction prompts remain adaptive. Startup,
  progression and combat instructions were removed. Victory is a short event.

## Native evidence

| Check | Captures |
| --- | --- |
| Fresh world and first tools | [Clean HUD](empty.png) · [Hands](hands.png) · [Crafting](craft.png) |
| Open travel | [Sky before engagement](sky.png) · [Dungeon](dungeon.png) |
| Flight, health and damage | [Full bar](wizard.png) · [Bow and return fire](combat.png) · [Sword](melee.png) · [480×270](compact.png) |
| Completion and ordinary mobs | [Victory](victory.png) · [Creature damage](creature.png) |
| Controls | [Gamepad hit and stair prompt](pad-travel.png) · [Xbox crafting](xbox-craft.png) · [PlayStation inventory](playstation-pack.png) · [F9 inspector](inspector.png) |

## Verification and limits

**Automated.** `cargo fmt --check`, locked all-target Clippy with warnings
as errors and locked tests passed without default features (16), with the
default game (180) and with `debug-tools` (187). The two game configurations
also have 20 ignored tests each. [Journey tests](../../../src/player/gameplay/tests/journey.rs)
use generated materials and actual recipes on seeds 42, −173 and 9191,
skip distance between sites and finish with a sword. Additional tests cover
ore gates, replacement, interruption, unloading, pause, projectiles, death,
duplicate hits, unchanged sprint speed, HUD fill and digit pixels.

**Scripted native gameplay.** Seed 42, optimized Bevy, Vulkan, RTX 5060.
The default game received a startup smoke check. The `debug-tools` replay
walks from empty spawn through crafting a pick, supplies gear, positions the
player at generated stairs and uses keyboard and injected Bevy gamepad input.
It visits Sky before the Dungeon, aims with the right stick, fires with R2
and leaves with D-pad up. It returns at full boss health, stages the player
at one heart for death, then travels through the underground layers and
fights again with bow and sword. Separate combat, farming, construction
and gamepad replays passed. The layer replay completed six round trips
through all six layers. The gamepad and progression routes ran at all
three sizes below. The silent recording uses every third rendered frame at 20 fps with
F9 closed. It covers the final attempt. A temporary capture driver requested
two screenshots on the same victory frame and missed its exit trigger;
the recording uses the complete contiguous frames through victory. Normal
replays exited successfully.

**Visual review.** Inspected native frames at 480×270, 1280×720 and
1920×1080, including bar depletion, flight poses, shadows, hit feedback,
clean HUD, prompt families and F9. Extra world zoom on the smallest screen
can crop distant enemies and numbers; the compact replay uses normal zoom.
The HUD scales separately. No physical controller, manual F9 button pass or
human combat playtest was performed. The equipped replay wins quickly;
close-range shots leave little reaction time. Lower-tier equipment, irregular
cloud edges and other enemies need human balance testing.

```sh
cargo test --locked journey
MINICRAFT_CAPTURE="$(mktemp -d)" MINICRAFT_PLAY=progression \
  cargo run --locked --release --features debug-tools --bin minicraft-rust-edition
```

Other modes: `progression-native`, `progression-large`, `gamepad`, `combat`,
`farm`, `construction` and `layers`. Use a fresh empty capture directory
per run.

## Earlier survival evidence

The [route log](route.csv) and [frame samples](frames.csv) belong to the
superseded implementation at `f82bc7a`. Its encounter results and timings
cannot be used to evaluate this revision. Historical survival checkpoints:
[workshop](workshop.png), [first evening](evening.png), [iron](iron-pick.png),
[gold](gold.png), [gems](gems.png) and [placed torch](torch.png).
