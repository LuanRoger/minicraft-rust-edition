<h1 align="center"><img alt="Minicraft Rust Edition" src="assets/title.png" width="400"></h1>

An independent Rust and Bevy experiment in top-down procedural terrain. Explore on foot, swim, gather resources and manage a small inventory.

See the [gameplay screenshots, replay and measurements](docs/benchmark/gameplay/README.md).
Look for tree groves, stairs down, and chests in abandoned villages. Stairs and chests are surface landmarks for now.

[Compare the original and remastered scenes](docs/benchmark/remaster/README.md) or [run the screenshot checks](docs/benchmark/remaster/README.md#reproduce-the-captures).

The player uses Minicraft+’s default Paul skin and swim graphics from the
bundled `skins.png` and `hud.png`. The inventory uses the supplied GUI
sheets and item sprites under `resources/assets/textures/`. See the upstream
[credits](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/Credits.md)
and [GPLv3 license](https://github.com/MinicraftPlus/minicraft-plus-revived/blob/65420db46b8a32fdc81182d1eb7468e959051671/LICENSE).

## Project documentation

- [Plan and milestones](docs/plan.md)
- [Terrain design and validation](docs/terrain.md)
- [Water rendering stages](docs/water.md)
- [Environment plan and visual checks](docs/environment.md)
- [Environment captures and performance](docs/benchmark/environment.md)
- [Lighting, materials and player rendering](docs/remaster.md)
- [Benchmarks](docs/benchmark/README.md)
