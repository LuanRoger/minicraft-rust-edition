# Survival progression: play checks and measurements

See [the route and controls](../../progression.md) for the recipes, stairs,
attack cues and rewards. Progress lasts for one world session.

## What changed and why

The previous start supplied tools and food. Worn tools could be restored
with stamina, dropped tools returned at a distance, and creature loot could
bypass mining. A fresh character now earns the first tools from trees and
rock. A stone axe takes three blows per tree versus six by hand, so its
24 uses buy eight trees. Every required tool and relic can be made again.
Zombies and knights no longer provide iron or gems. A ruin chest can still
save a trip for basic supplies. Its contents persist when emptied.

The read-only [Java reference at 65420db](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671)
informed the review of `Player`, `Recipes`, `RockTile`, `OreTile`,
`ObsidianKnight` and `AirWizard`. The Rust implementation uses its own
resource costs, order of encounters, stair courts, patterns and rewards.
Java's rock and ore interactions charge stamina according to tool level
and consume durability. Here, hands can always replace basic equipment;
the wrong pick spends nothing on a gated deposit. The first anvil gives
players a reason to return from Iron. Both guardians use delayed attacks
and phase changes. The warning and the hit use the same target and
pattern even if the boss crosses half health during the warning.
The existing route through Iron, Gold and Lava remains traversable while
under-equipped. The ore gates and the Sky seal enforce the progression.

## Native survival run

Seed **42**, release with `debug-tools`, 1280×720. A temporary test driver
read the map, inventory, enemy positions and recipe book and sent keyboard
events through Bevy. It walked dry paths, selected items through the bag,
crafted at actual stations, used stairs, fought enemies and slept in a
crafted bed at sunset. No item grants, teleports, health edits, invulnerability
switch or clock seeks. Ordinary recruitment, hunger, durability and weather
stayed active. Simulation stepped at 60 Hz independently of wall time.
The map knowledge and fast menu navigation make this a feasibility test;
its elapsed time is a poor estimate for a new player.

An early trip without armor reached the Lava stairs with two hearts and
ended in death. The next attempt used iron mail but had no free slot to
recover the anvil before summoning. Leaving the bed and loom at camp solved
that. The summon prompt now gives the six-tile clearance requirement.
The first complete run showed Daykite could be chased almost continuously
at close range. Changing its flight to four perches gives melee fighters
more ground to cover.

### Seed 42 checkpoints

| Step | Action | Hearts | Hunger |
| ---: | --- | ---: | ---: |
| 27 | [Empty inventory at spawn](begin.png) | 20 | 100.0 |
| 359 | [First pick](pick.png) | 20 | 92.3 |
| 3,306 | [Workshop and bed](workshop.png) | 20 | 70.6 |
| 12,729 | [Sunset](evening.png) → sleep until 06:00 | 20 | 64.5 |
| 15,714 | [Iron pick, sword and mail](iron-pick.png) | 20 | 57.0 |
| 17,548 | [Gold and lapis](gold.png) | 20 | 70.7 |
| 19,753 | [Lava gems](gems.png) | 20 | 93.6 |
| 21,221 | [Dungeon forge](dungeon-forge.png) → [Ember Core ready](kilnback-ready.png) | 20 | 99.8 |
| 21,880 | [Kilnback defeated, Sky open](open.png) | 10 | 88.9 |
| 25,409 | [Dawn Prism](daykite-ready.png) → [Daykite defeated](dawn.png) | 16 | 73.0 |
| 25,481 | [Returned to the Surface and crafted eight arrows](sandbox.png) | 16 | 72.9 |

[Full action log](route.csv) with tile coordinates, world time, vitals
and creature counts. This records completed actions, not individual keys.
The temporary driver is outside the shipped game. At 60 steps/s the run
took 7 min 5 s, including roughly 157 s waiting for sunset. The gem sword
spent 25 uses on Kilnback and 16 on Daykite. The second duel took only
6.6 s with continuous tracking. This shows the strength of a prepared
melee build; human difficulty remains unmeasured. These captures predate
the final belt break alert and `GUARD` countdown.

## Reproducible checks

```sh
cargo test --locked journey
MINICRAFT_CAPTURE="$(mktemp -d)" MINICRAFT_PLAY=progression \
  cargo run --locked --release --features debug-tools --bin minicraft-rust-edition
```

- [Generated route tests](../../../src/player/gameplay/tests/journey.rs):
  seeds 42, −173 and 9191. The main test uses generated materials, crafts
  through the recipe book and wins both fights with a gem sword. It moves
  the player directly between work sites and omits natural recruitment.
  Other cases cover tool replacement, station access, insufficient tiers,
  the first night, interruption, death, retries, a mid-warning phase change
  and simultaneous lethal arrows with a full bag.
- [Native progression replay](../../../src/debug/capture/progression.rs):
  walks from spawn to the tree and rock and makes the first pick. It then
  jumps between sites, verifies the sealed Sky stair, prepares both relics,
  gem mail, a gem bow, 90 arrows, food and a torch. Travel uses normal stair
  input and streaming. Both fights use normal aim, movement, food and attack
  controls. The capture preset pauses the day clock and replays weather.
  A fresh directory is required per invocation.
  [Empty](empty.png) · [Hand gathering](hands.png) · [Drops](harvest.png) ·
  [Crafting](craft.png) · [Sealed stair](sealed.png)
- Separate native replays passed for gathering (`small`), `build-small`,
  `inventory-native`, `farm`, `combat`, `layers`, `materials`, `motion`
  and `gamepad-native`. The layer sweep starts
  with Sky open. [Knockout](knockout.png) and [respawn](respawn.png) are
  from staged combat. [Xbox crafting](xbox-craft.png) and [PlayStation
  inventory](playstation-pack.png) use injected Bevy device state. No
  physical controller or human playtest.

| Prepared encounter | Warning and response |
| --- | --- |
| Kilnback | [Charge](charge.png) → sidestep; [quake](quake.png) → back away; [exposed](exposed.png) → attack |
| Daykite | [Volley](volley.png) → move between rays; [lightning](lightning.png) → leave the rings; [victory](victory.png) |

Final checks: `cargo fmt --check` and locked all-target Clippy with
`-D warnings` passed for all three configurations. Locked tests passed:
16 generator-only, 179 default and 186 with `debug-tools` (20 ignored
in each game build). The default release opened a native window and ran
for eight seconds before intentional shutdown. The interactive evidence
here comes from the release build with `debug-tools`.

## Balance and environment

The first afternoon grew from 150 to 210 seconds. Rest starts after 0.32 s
instead of 0.65 s, restoring 38 stamina/s when fed, previously 22. Hunger
cost per stamina spent fell from 0.10 to 0.05. Apples restore 18 food;
cooked meat restores 70. Cows take eight damage to kill, pigs and sheep
six. Sky now recruits rank-three slimes and skeletons with an eight-hostile
budget. Surface recruitment and existing pathfinding remain in use.

Across 16 seeds × ten 840-second days, one sample per second of natural
weather targets gave 13,668 wet samples (10.17%, rain ≥ 0.15) and 3,523
heavy samples (2.62%, rain ≥ 0.8) out of 134,400. These are front targets;
the displayed conditions transition gradually. Cave ambient strength fell
from 0.53 to 0.12 and the personal light from a 126-pixel radius at 2.35
intensity to 52 at 1.35. Placed lights keep their existing falloff.

At the same Iron stair, mean grayscale in the central 280×280 pixels
rose from **45.71** [in personal light](iron.png) to **62.69** [with a
torch](torch.png), on a 0–255 scale. The [Dungeon landing](dungeon.png)
measured **23.22**, rising to **46.64** during the [charge](charge.png).
These ImageMagick `-colorspace Gray` measurements include the whole
rendered scene within the crop, including effects.

## Encounter cost

Seed 42, 1280×720, Linux, Ryzen 7 5700X, RTX 5060, Vulkan 620.85.02,
optimized `debug-tools`. Three fresh `progression` processes completed
both ranged duels. The baseline is the same landing immediately before
summoning. Values are pooled **median / p95** over the three runs.

| Scene | Frames | Frame interval ms | Camera CPU ms | Camera GPU ms | Creature simulation µs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dungeon idle | 243 | 1.064 / 1.184 | 0.218 / 0.248 | 0.207 / 0.227 | 0.892 / 1.633 |
| Kilnback | 2,958 | 1.163 / 1.471 | 0.229 / 0.274 | 0.209 / 0.229 | 0.270 / 0.892 |
| Sky idle | 243 | 1.238 / 1.420 | 0.220 / 0.256 | 0.210 / 0.227 | 0.902 / 1.804 |
| Daykite | 3,190 | 1.305 / 1.537 | 0.225 / 0.265 | 0.223 / 0.244 | 0.691 / 1.583 |

[Individual runs](frames.csv) include frame windows and shadow GPU times.
Pair `sample` (interval, camera CPU/GPU, shadow GPU in ms) with the next
`simulation_us` by local tick and layer. Use ticks 30–110 idle and 125
through the last tick minus 15 for fighting. Sort each column and take
zero-based index `floor(0.95 × count)` for p95. Camera GPU medians rose
by about 0.002 ms and 0.013 ms respectively. Sampled maxima at 60-tick
intervals were 87 and 144 sprite components, 117 image assets and 25
resident chunks. These counts include shared pools and omit transient peaks.

Simulation includes ordinary creatures and projectiles. Summoning puts
the local population to sleep, so lower times can reflect fewer active
actors. CPU and GPU diagnostics can lag and overlap. Frame intervals
include capture work, logging and presentation. Across the final runs,
fight medians ranged from 1.06–1.22 ms and 1.27–1.39 ms. A separate
earlier batch ran near 16.67 ms (p95 16.71 ms in both fights). Simulation
uses fixed time in both cases. The large difference in pacing limits
cross-run comparisons. Only one machine was measured.
