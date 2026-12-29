<h1 align="center"><img alt="Minicraft Rust Edition" src="assets/title.png" width="400"></h1>

An independent Rust and Bevy experiment in top-down procedural terrain. Explore six connected layers, swim, gather resources and manage a small inventory.

## Run

```sh
cargo run --locked --release
```

Move with **WASD**, sprint with **Left Shift**, select **1–6**, and hold **Space**
to use a tool. **2** selects the starter pickaxe. Use **E** to open the bag:
the bottom row gives compass bearings to nearby stairs. Walk onto the tile
and press **F** to travel. **Q** drops one item. Keep clear of lava.
Edits and uncollected items stay on their own layer. Nothing is saved to disk.

Run with `--features debug-tools` for the **F3** layer selector and terrain
preview, and **F6** lighting controls. See the
[six-layer gallery, design and measurements](docs/benchmark/layers/README.md).

For the first descent on the default seed, walk 6 tiles east, 27 north
and 19 west from spawn. The stair is at the edge of the rock face.
See the [gathering and inventory guide](docs/benchmark/gameplay/README.md).

[Compare the original and remastered scenes](docs/benchmark/remaster/README.md) or [run the screenshot checks](docs/benchmark/remaster/README.md#reproduce-the-captures).

The player uses Minicraft+’s default Paul skin and swim graphics from the
bundled `skins.png` and `hud.png`. The inventory uses the supplied GUI
sheets and item sprites under `resources/assets/textures/`. The new layers
use the bundled stairs, dirt, ash, ore, obsidian, lava and cloud tile art.
See the upstream
[credits](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/Credits.md)
and [GPLv3 license](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/LICENSE).

## Project documentation

- [Sky and Lava: native comparisons, rendering and transition memory](docs/benchmark/sky-lava/README.md)
- [Plan and milestones](docs/plan.md)
- [Terrain design and validation](docs/terrain.md)
- [Water rendering stages](docs/water.md)
- [Environment plan and visual checks](docs/environment.md)
- [Environment captures and performance](docs/benchmark/environment.md)
- [Lighting, materials and player rendering](docs/remaster.md)
- [Benchmarks](docs/benchmark/README.md)
