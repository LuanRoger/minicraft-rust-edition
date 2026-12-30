# Creatures and combat

This records the first combat implementation. See [Wildlife and survival](../wildlife/README.md)
for the current population rules, combat effects, lifecycle and timings.

On seed 42, start with **2** and mine three stone. Chop two wood. Press
**C** to make a sword (two stone, one wood) and eight arrows (one stone,
one wood). A sheep supplies enough cloth for a bench-made bow. Carry a
light underground and leave room for loot. An iron sword kills a cow in
one swing; an iron bow wounds a skeleton, giving it time to shoot back.

| Morning | Night |
| --- | --- |
| ![Cow, pig and sheep on grass](pasture.png) | ![Bow, arrow and ammo count in local light](bow.png) |
| ![Iron sword, impact and moving shadows](sword.png) | ![A skeleton shoots back](return-fire.png) |
| ![Two drops from a cow](loot.png) | ![A lit fuse warns the player to run](fuse.png) |
| ![Beef and hide transferred to the belt](collected.png) | ![Combat defeat, with worn armor still equipped](knockout.png) |
| ![The player returns with the same seven arrows](respawn.png) | ![Natural Dungeon population on the six-layer route](06-Dungeon-night.png) |

The combat replay places encounters on a generated clearing and sets health
to one for the fuse demonstration. It uses live controls, collision, damage,
inventory and rendering. The Dungeon example uses ordinary spawning.

## Play and progression

**WASD** moves. Hold an arrow key to face independently. **Space** uses
the selected item. A visible creature in reach takes precedence over
harvesting with a tool. Food, building items, storage and repairs keep their
existing actions. Select an empty slot to punch. Swimming restricts attacks.

| Attack | Damage | Reach in pixels | Cooldown | Stamina |
| --- | ---: | ---: | ---: | ---: |
| Hand | 1 | 19 | 0.39 s | 8 |
| Axe or pick | tool power + 1 | 19 | 0.39 s | 8 |
| Stone / iron / gem sword | 4 / 6 / 9 | 25 | 0.32 s | 8 |
| Wood / iron / gem bow | 3 / 5 / 8 | 256 | 0.52 s | 12 |

The closest visible target in a forward cone gets the hit or guides the
initial aim of a shot. Arrows fly straight, so movement and cover matter.
Each shot consumes one arrow anywhere in the bag and one use of the bow.
Melee equipment loses one use on contact. At zero uses, release and press
Space again to repair with 30 stamina. Rest between attacks to recover.

**Space** equips or swaps selected armor. **U** removes it if a slot is
free. Leather, iron, scale and gem armor absorb 1, 2, 3 and 4 damage,
respectively, with a minimum loss of one health per hit. The bar below
hunger tracks the remaining 18, 32, 44 or 60 hits. The last hit breaks
the armor. Damage immunity lasts 1.2 s after a combat hit. Hunger,
drowning, cactus and lava use the existing environmental damage rules.
Meat gives 16 food raw or 70 after cooking at an oven.

At zero health the HUD names the cause. After 1.6 s the game places the
player near the current layer's origin with full vitals and five seconds
of protection from enemies. Lost position and spent resources are the
penalty. The bag, armor, remaining durability, chests, drops and edits
survive. No new disk format is involved.

| Layer | Population and challenge |
| --- | --- |
| Surface | Cows drop beef and hide, pigs drop pork, sheep drop cloth. From 18:00 to 06:00, zombies, slimes, skeletons and creepers join them. Sleeping clears the night threat. |
| Sky | Sheep among rank 2 slimes and skeletons. Avoid being pinned at island edges. |
| Iron | Rank 0 zombies, slimes and archers. Try a sword and leather armor. |
| Gold | Rank 1 zombies, archers, creepers and snakes. Combine scales with gold at the anvil. |
| Lava | Rank 2 slimes, creepers, snakes, archers and knights. Lava limits escape routes. |
| Dungeon | Rank 3 knights, archers, snakes and zombies. A knight deals six damage before armor and has 22 health. |

Each hostile rank adds three health and one attack damage. Slimes move
in bursts and drop seeds; snakes close quickly and drop scales. Zombies
carry cloth and occasionally iron. Skeletons keep their distance and drop
arrows. Knights resist knockback and yield gold bars with a chance of a
gem. Kill a creeper for torches, or break sight or move more than 43 pixels
away during its 0.95 s fuse. A detonation hurts the player and consumes
the creeper without loot. Structures are safe from blast damage.

The [reference](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671/src/client/java/minicraft)
informed contact attacks, grazing animals, depth variants, hopping slimes,
archers, fuses and the cloth/hide loop. Its `Level`, `Mob`, `EnemyMob`,
species and `Arrow` classes clarified roles and sheet ordering. The Rust
implementation uses independent rules for spawning, steering, aim assist,
damage, equipment wear, protected camps and respawning. The supplied
artwork retains the [project credits and license](../../../README.md).

## Architecture and alternatives

- [Simulation](../../../src/player/gameplay/creatures.rs) lives alongside
  the bag and drops in the Bevy `Game` resource. One gameplay update owns
  all transfers. Compact vectors hold up to 48 creatures and 32 arrows.
  A pool of Bevy entities presents the creatures; pooled effect sprites
  present arrows, drops and impacts. This keeps death, wear and pickup in
  one ordered update without deferred entity commands between them.
- Every half-second a 7×7 neighborhood of six-tile sites offers up to
  four hashed candidates per site. Seed, layer and signed home coordinates
  choose the candidates. The live stream, including its edits, decides
  eligibility. A creature keeps its site when crossing a chunk boundary.
  Exclusion radii are 72 pixels for animals and 136 for enemies. Construction
  suppresses spawning within 12 tiles in either axis, including across
  signed chunk edges. Empty unloaded tiles never qualify.
- Leaving a layer clears living creatures and shots. A 120-second
  active-play cooldown for each kill or detonation survives travel and
  eviction. The combined budget of 512 living and cooling sites pauses
  recruitment at saturation. This avoids an ever-growing map of visited
  terrain. The existing layer drop lists retain up to 128 entries each.
  Lethal damage reserves all required drop slots before removing a creature.
  Partial pickups leave the remainder. Ordinary loot expires after 180
  seconds of active layer time; tools keep their existing protection.
- [Movement](../../../src/player/gameplay/creatures/movement.rs) subdivides
  slow frames, reuses the player's four-corner collision and slides in
  steps of at most two pixels. Sight and [combat](../../../src/player/gameplay/combat.rs)
  check solid cells and diagonal corners. Pursuit starts within 158 pixels
  and decays after losing sight. Direct steering handles open ground; a
  bounded four-way breadth-first search finds a short detour around new
  obstacles. Only blocked, alert creatures need that search. Decisions
  are staggered; actors beyond 288 pixels stop moving. Animals flee injury
  and nearby hostiles. A soft separation check reduces crowd overlap.
- Closed doors, fences and furniture obstruct bodies and fire. Open doors
  and paid floors admit creatures. Building and closing doors check occupied
  footprints. Snakes and slimes can cross shallows at reduced speed.
  Creatures avoid lava, void and deep water. Contact debris reuses the
  weather-aware surface logic, with smaller splashes and no player wake.
- [Artwork](../../../src/player/art.rs) uses the original 16×16 frames
  in a shared player atlas. Four-column sheets hold down, up, right A and
  right B; vertical strides and left-facing poses use mirroring. Slimes
  and creepers use two phases; only the woolly sheep row is used. The four
  8×8 arrow cells are right, left, up and down. The held tool is captured
  at attack time. A common mesh tag selects the lit frame, mirror and
  damage tint. Ground position sets draw order.
- [Shadow masks](../../../src/rendering/reflection/shadows/assets.rs) are
  computed once from the same frame alpha, including mirrors. All 216
  additional 24×24 RG8 layers use 248,832 bytes of texel data. The existing
  [projected pass](../../../src/rendering/reflection/shadows/gpu.rs) uploads
  at most 784 bytes of moving caster instances per frame in a reserved
  buffer tail. Static scene vertices stay cached. Only the player mask
  receives the held-tool silhouette. This avoids another render pass or
  per-frame mask baking.

## Measurements

Linux x86-64, Ryzen 7 5700X (8 cores / 16 threads), RTX 5060, NVIDIA
620.85.02 Vulkan, Rust 1.100.1, Bevy 0.20.1, locked release with
`debug-tools`. One process per revision, seed 42, 1280×720, 25 resident
chunks, six circuits of 11 visits from Surface through Sky, all caves
and back. Fixed 60 Hz simulation; elapsed times below measure actual
work. The first circuit includes screenshot readbacks. The other five
provide 11,000 samples per revision (two 100-frame windows per visit).
The player in the revised benchmark has combat protection to preserve
the fixed camera and full-health assertions. AI and projectiles run.

| Median / nearest-rank p95, ms | Baseline `0cbaa8c` | With creatures |
| --- | ---: | ---: |
| Frame interval | 1.2403 / 1.6470 | 1.2857 / 1.7503 |
| Camera CPU | 0.2160 / 0.2542 | 0.2296 / 0.2696 |
| Camera GPU | 0.2660 / 0.3561 | 0.2790 / 0.3597 |
| Projected shadow GPU | 0.01485 / 0.01690 | 0.01587 / 0.01843 |
| Stair arrival (60 transitions) | 4.137 / 5.471 | 4.046 / 5.158 |
| Full residency (60 transitions) | 18.467 / 22.266 | 18.391 / 21.745 |

Median frame interval rose by 45 µs, including about 1 µs more GPU time
in the shadow pass. CPU and GPU measurements overlap. Per-circuit frame
medians ranged from 1.181–1.353 ms before and 1.262–1.308 ms after.
The ranges overlap; these runs cannot establish a streaming speedup or
isolate every change. Maximum sampled process RSS was 740,480 versus
751,388 KiB, including GPU driver and capture costs.

The [density test](../../../src/player/gameplay/creatures/tests.rs) times
seven batches of 16 × 180 updates at 60 Hz per population. Two generated
chunks, seed 42, zero terrain frequency and vegetation, mixed animals,
archers, zombies, snakes, slimes and knights, initial distances 48–147
pixels. Includes vitals, AI, collision, projectiles and effect emission.
Excludes spawning, the renderer and the Bevy schedule. Values are µs per
update, median of batch averages, with min–max in parentheses.

| Creatures | Direct movement | With group spacing |
| ---: | ---: | ---: |
| 0 | 0.010 (0.010–0.012) | 0.010 (0.010–0.011) |
| 12 | 1.999 (1.977–2.069) | 2.231 (2.228–2.327) |
| 24 | 4.047 (4.029–4.076) | 4.730 (4.694–4.777) |
| 48 | 8.171 (8.127–8.217) | 10.611 (10.580–10.645) |

The direct version let multiple attackers converge on the same pixels.
The second build added pairwise spacing and the site budget. At the cap
the extra cost was about 2.4 µs/update in this field. That supports keeping
linear target scans and a bounded pairwise check. A spatial index, worker
pool and GPU simulation were not benchmarked. A maze full of blocked
attackers may cost more than the field.

The separate 50-circuit soak completed 500 reciprocal stair transitions.
Surface checkpoints held 455 ECS entities, 124 images, 25 each of terrain,
water and floor materials and no pending chunks. Process RSS rose from
531,020 KiB on lap 1 to 705,752 on lap 10 and 714,652 on lap 50. The last
GPU allocator sample reported 52,871,008 allocated bytes in 268,435,456
reserved bytes. Stable counts and bounded simulation state do not prove
flat process memory over an unlimited session.

## Reproduce and verify

Use a fresh capture directory per run. Run the `layers` command once
from an unmodified checkout of `0cbaa8c` as well, retaining its log as
`base.log`. No reference checkout is needed to build or run.

```sh
cargo build --release --locked --features debug-tools
out=$(mktemp -d)
for mode in combat layers soak motion build construction inventory materials medium; do
    MINICRAFT_CAPTURE="$out/$mode" MINICRAFT_PLAY="$mode" \
        target/release/minicraft-rust-edition > "$out/$mode.log" 2>&1 || exit 1
done
python3 docs/benchmark/creatures/summarize.py base.log "$out/layers.log"
cargo test --locked --release --features debug-tools --bin minicraft-rust-edition \
    creature_cpu -- --ignored --nocapture --test-threads=1
```

`F2` shows creature, alert and projectile counts. The layer log includes
the same three numbers at day/night checkpoints. All nine native replay
modes completed. The first Surface visit reported 22 residents at noon
and 37 at midnight. The combat sequence checks ammo, incoming damage,
knockout, respawn, both ground drops and collection. Window-level XTest
input exercised the default and developer builds under XWayland; inspected
inventory, crafting, movement, empty-hand selection and the F2 panel.

`cargo fmt --check`, locked all-target Clippy with warnings denied and
locked tests passed for generator-only, default and `debug-tools` builds
(16, 136 and 142 ordinary tests respectively). The 16 opt-in binary
tests/benchmarks and the Vulkan water ray-query integration test also ran.
Coverage includes signed crossings, simulated eviction and reload, recent
kills, long exploration, shielded rooms, chasing around walls, shallow
water, cooldowns, breakage, conservation under full inventories, equipment
sprites after switching slots and all mirrored shadow masks.

**Limits.** Live positions, partial wounds and arrows end with residency.
Large clearings more than 12 tiles from any construction can still spawn
creatures, even inside a very large perimeter. Wide views may show
recruitment beyond the safe radius. Movement searches at most 17×17
tiles. Actors can overlap during knockback or when passing the player.
Arrows use the nearest cardinal pose. Creatures use the player's shadow
projection height and do not cast separate local-light occlusion rays.
Balance was checked with scripted encounters and short window sessions;
a full unassisted progression run remains unverified. No bosses, breeding,
multiplayer or persistent saves are included.
