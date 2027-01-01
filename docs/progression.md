# Survival and the Sky encounter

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

The belt shows the broken item's name for 1.6 seconds. `GUARD` counts down
seconds of combat protection: one on arrival and five after respawning.
It does not protect against hunger or lava.

| Destination | Preparation and next step |
| --- | --- |
| Surface | Hold Use at a tree and a rock. Make a pick, axe and workbench. Six stone at the bench make a furnace. For the first night, weave flowers or cactus at a loom, or shear sheep for cloth. Make a bed from two cloth and three planks. |
| Iron caves | A stone pick mines iron. Smelt one ore with one wood for two bars. Make an anvil at the bench with three bars and two stone. Two bars and one wood make the iron pick at the anvil. |
| Gold grotto | Use the iron pick for gold and lapis. Smelt gold with wood. |
| Lava depths | Avoid lava and mine gems with the iron pick. Two gems, a gold bar and an iron bar make a gem pick. |
| Obsidian dungeon | Mine obsidian with the gem pick. Combine it with gems and gold bars for gem mail at the anvil. |
| Sky | Take any Surface up stair. A gem pick mines Sky ore. The wizard is already here, even on a first visit. |

Hand crafting groups usable recipes first. Stand within one tile of a
workshop, including diagonally, or face it and interact to focus on that
station. Carry a portable anvil or return to camp. Keep a few bag slots
free for recovered stations. Stairs stay open in both directions.

## Fighting

Use **F** or **D-pad up** for travel in either direction. The bag shows
bearings to nearby stairs. The Dungeon is optional. A sword, bow, armor
and food are useful preparation. Broken tools need replacements.

The wizard hovers nearby. Approach within four tiles or land a hit to
engage. The bar at the top tracks its health. The wizard flies into sword
reach, pauses to shoot and fires more frequently as its health falls.
Ordinary creatures remain active. Open inventory or a station to pause.

Move away to break pursuit or take the stairs back to the Surface.
The wizard recovers for the next attempt. Death returns you to the
Surface with your equipment. Victory lasts for the world session. You can
continue exploring, building, gathering and crafting after the fight.

## Development

**F9 → Bosses & Progression** with `debug-tools` shows availability,
vitals, armor wear, boss health, movement, shot timing and completion.
Use the layer buttons to travel, **Reset / respawn** to make the encounter
available again and **Engage** to start it. Damage and defeat use the
normal hit path. **Kill player** exercises the respawn path. The test gear
button adds equipment to free slots. AI pause and single-step also apply
to the wizard.

See the [revision report, native captures and replay commands](benchmark/progression/README.md).
