<h1 align="center"><img alt="Minicraft Rust Edition" src="assets/title.png" width="400"></h1>

An independent Rust and Bevy top-down game. Explore six connected layers, gather resources, forge equipment and defend a furnished camp.

## Run

```sh
cargo run --locked --release
```

The game starts at the title screen. Continue a saved world or create a new
world with a random or numeric seed.

On a controller, move and aim with the two sticks. Use **RT/R2** for tools
and attacks, **A/Cross** to interact, **X/Square** to craft, and **Y/Triangle**
for inventory. **Menu/Options** pauses and resumes; **Esc** pauses from the
keyboard outside menus. See [controls, captures and input notes](docs/gamepad/README.md).
Linux game builds require `pkg-config` and the development files for `libudev`.

Move with **WASD**, sprint with **Left Shift**, select **1–6**, and hold **Space**
to gather. Start empty: face a tree for wood, an apple and an acorn. Break
rock for stone. Craft a pickaxe from three stone and one wood, or an axe
from two stone and one wood. Tools break on their last use. Use **E** to open
the bag for bearings to nearby stairs. Walk onto a stair
and press **F** to travel. **Q** drops one item. Keep clear of lava.
Edits and uncollected items stay on their own layer. Use the pause menu to
save or save and return to the title. See [saving and portability](docs/saving.md).

Aim with the **arrow keys** while moving. **Space** attacks with a sword,
tool or empty hand; a bow draws arrows from your pack. Craft a stone sword
with **C**, a bow at a workbench and better weapons at an anvil. Select
armor and press **Space** to wear or swap it; **U** returns it to your pack.
Cook meat at an oven. Surface enemies arrive gradually at dusk. Break line
of sight or back away from a flashing creeper. Stone protects your camp;
wooden walls and fences can break and drop salvage. When knocked out, you
return to the Surface with your gear and five seconds of combat protection.
See [combat and progression](docs/benchmark/creatures/README.md) and
[wildlife, survival runs and combat captures](docs/benchmark/wildlife/README.md).

The pack holds 24 slots including the six hotbar slots. Chests hold 36.
**H** splits a stack, **T** sorts, **Enter** transfers as much as fits and
**Space** transfers one in storage. **G** deposits matching items and **V**
deposits all eligible stacks. Both protect tools and the hotbar.
See [construction and inventory](docs/benchmark/refinement/README.md) for examples.

**C** shows hand recipes and nearby stations first. Distant recipes show the
station you need. Your bag, storage and crafting pause survival and combat.
Turn one wood into planks, then make a bench with four
planks and another wood. Select it, aim with the **arrow keys** and press
**Space** to place it. Face it and press **R** to craft or **X** to recover it.
See [Crafting & Building](docs/benchmark/building/README.md) for controls,
progression, captures and measurements.

**Sky:** use any Surface up stair. Approach the flying wizard or land a shot
to start the fight. You can leave to prepare and try again. Bring torches
and food underground to mine materials for better weapons and armor.
See the [survival route and encounter notes](docs/progression.md).

**Start a garden:** gather seeds from ferns, craft a hoe from two wood with
**C**, then press **Space** facing clear grass. **R** plants a seed or vegetable
and harvests a ripe crop. **X** restores an empty plot. Water within three
tiles doubles growth; rain and a watering can help inland. Bake three wheat
into bread at the oven. Plant acorns on open grass and cactus on sand.

Hold wheat to lead cows and sheep, or carrots or potatoes for pigs. **R** feeds
an animal. Feed a nearby pair within a minute for a calf, lamb or piglet.
Use **Space** with shears on sheep, or with a rod at water to cast and reel.
See [farming, animal care and fishing](docs/benchmark/farming/README.md)
for yields, controls, screenshots and measurements.

Run with `--features debug-tools` for the **F3** layer selector and terrain
preview, **F6** lighting controls and **F9** Entities & AI. Inspect a creature,
show detection ranges, pause and step AI, or spawn test creatures. See the
[six-layer gallery, design and measurements](docs/benchmark/layers/README.md).
**F10** opens the [audio debugger and mixer](docs/audio.md).

For the first descent on the default seed, walk 6 tiles east, 27 north
and 19 west from spawn. The stair is at the edge of the rock face.
See the [gathering and inventory guide](docs/benchmark/gameplay/README.md).

[Compare the original and remastered scenes](docs/benchmark/remaster/README.md) or [run the screenshot checks](docs/benchmark/remaster/README.md#reproduce-the-captures).

The player uses Minicraft+’s default Paul skin and swim graphics from the
bundled `skins.png` and `hud.png`. Creature and arrow sheets come from
`resources/assets/textures/entity/`. The inventory uses the supplied GUI
sheets and item sprites under `resources/assets/textures/`. The new layers
use the bundled stairs, dirt, ash, ore, obsidian, lava and cloud tile art.
See the upstream
[credits](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/Credits.md)
and [GPLv3 license](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/LICENSE).

## Project documentation

- [Survival route](docs/progression.md) and [playtest evidence](docs/benchmark/progression/README.md)
- [Sky and Lava: native comparisons, rendering and transition memory](docs/benchmark/sky-lava/README.md)
- [Plan and milestones](docs/plan.md)
- [Application lifecycle and text resources](docs/application.md)
- [Portable player settings](docs/settings.md)
- [Terrain design and validation](docs/terrain.md)
- [Water rendering stages](docs/water.md)
- [Environment plan and visual checks](docs/environment.md)
- [Environment captures and performance](docs/benchmark/environment.md)
- [Lighting, materials and player rendering](docs/remaster.md)
- [Benchmarks](docs/benchmark/README.md)
