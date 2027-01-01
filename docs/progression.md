# Survival and the two seals

The first afternoon lasts 210 seconds. A full day lasts 840 seconds. The
clock starts at noon. Prepare before descending: a torch costs one wood
and one fern seed for three lights. A tree yields three wood, an apple and
an acorn. Replant on grass. Bare hands can break rock, even underground.
Ruin chests contain bread, torches and a local find, once per chest.

Each of the 20 hearts represents one hit point. The 20 energy marks
represent 120 stamina. After 0.32 seconds of rest, recover 38 stamina per
second, or 18 when starving. The 20 hunger marks represent 100 hunger.
Eat to restore stamina and health immediately; allow 0.8 seconds between bites. At or above
65 hunger, recover one heart per six seconds out of danger.

The belt shows the broken item's name for 1.6 seconds. During a duel,
the attack warning stays visible. `GUARD` counts down seconds of combat
protection: one on arrival, five after respawning and four after a win.
It does not protect against hunger or lava.

| Destination | Preparation and next step |
| --- | --- |
| Surface | Hold Use at a tree and a rock. Make a pick, axe and workbench. Six stone at the bench make a furnace. For the first night, weave flowers or cactus at a loom, or shear sheep for cloth. Make a bed from two cloth and three planks. |
| Iron caves | A stone pick mines iron. Smelt one ore with one wood for two bars. Make an anvil at the bench with three bars and two stone. Two bars and one wood make the iron pick at the anvil. |
| Gold grotto | Use the iron pick for gold and lapis. Smelt gold with wood. Keep four lapis for the two challenges. |
| Lava depths | Avoid lava and mine gems with the iron pick. Two gems, a gold bar and an iron bar make a gem pick. |
| Obsidian dungeon | Mine obsidian with the gem pick. The anvil makes gem mail, an Ember Core (three obsidian, two lapis and a gold bar), and weapons. Summon Kilnback on the up stair with the core. |
| Sky | After Kilnback falls, use any Surface up stair. Mine Sky ore with the gem pick. At the anvil combine four Sky ore, two gems and two lapis for a Dawn Prism. Call Daykite on the Sky down stair. |

Hand crafting groups usable recipes first. Stand within one tile of a
workshop, including diagonally, or face it and interact to focus on that
station. Carry a portable anvil or return to camp. Keep a few bag slots
free for recovered stations. All down stairs and all
return trips stay open. Open the bag for a hint based on discoveries.

## Fighting

Select the appropriate relic on the landing and interact (**R**, **A**, or
**Cross**). Switch to a weapon. The dotted border marks the retreat line.
Keep solid construction more than six tiles from the stairs, including
diagonally. If you worked on the landing, pack up the stations first with
**X** or **right stick click**. Torches and floors are fine.

- **Kilnback** closes in, marks its charge and rushes along the indicated
  line. Sidestep. Leave the orange circle before the quake. Its shell takes
  one third damage rounded up until it opens after an attack. Below half
  health it closes distances faster and gives less warning.
- **Daykite** flies between four perches and marks a fan of arrows. Step between rays. Cyan
  rings lock onto your old position. Move clear before lightning strikes.
  In the second half, dodge seven arrows and three alternating horizontal
  or vertical strikes. Close in when it lands. Winning grants a permanent
  sprint bonus for this world (1.90× walking speed, up from 1.55×).
  The bag retains the victory message.

Death returns you to the Surface with your equipment. Retreat, layer change
and death end the current duel and clear its arrows. The relic is reusable;
you can retry at any matching landing at full boss health. You can forge
another relic if lost. The victory reward is a world milestone, so it
cannot fall on an inaccessible tile, overflow the bag or be collected twice.

## State and verification

`Game` owns the milestone (`Bound` → `SkyOpen` → `Dawn`), the discovery
bits, chests and active encounter. Future saves should store the milestone
alongside the world edits, inventory, chest contents including emptied
ruins, and discoveries. Resume outside combat. Changing generator settings
begins a fresh session; streaming and travel preserve the milestone. There
is no disk save.

The terminal stair generator clears a 13×13 court inside its chunk. One
active encounter uses the existing creature simulation substeps, arrow
budget, collision checks, actor atlas and shadow masks. Starting a duel
sends local creatures through their existing dormancy path. Recruitment
resumes afterward. The four guardian poses in `src/player/guardians.png`
are original pixel art. Relic icons come from the project's bundled item
textures; see the [asset credits](../README.md).

With `debug-tools`, **F9 → Bosses & Progression** shows the milestone,
vitals, armor wear and current attack, supplies a test kit, opens or resets
the seal, ends a duel or advances a boss to half health. **F3** can select
a layer for testing.
Normal travel still checks the Sky seal.

Run `cargo test --locked journey` for generated-site progression, the first
night, tier failures, interrupted fights and reward checks. See
[native validation](benchmark/progression/README.md) for the full route,
accelerated replay, screenshots and timings.
