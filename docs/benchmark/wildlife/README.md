# Wildlife and survival

**Seed 42 · native Vulkan · baseline `b22cc55`.** The largest change is the
pace of encounters. In the old build, eight enemies appeared within one
second while the player stood still at dusk. The new build introduces them
one at a time. A small camp survived the night. Travelling through open
water after dark remained dangerous.

## What changed on the surface

| Before | After |
| --- | --- |
| ![Crowded starting shore, 5 seconds](old-noon.png) | ![Same starting shore with smaller groups](noon.png) |
| ![Animals and new enemies near the stationary player, 155 seconds](old-dusk.png) | ![The dusk stop during gradual recruitment](dusk.png) |
| ![Travelling at night in the original build](old-night.png) | ![Night travel in the revised build](night.png) |

The first two pairs show the same route stops. The last pair shows the
same elapsed time; collisions, knockback and deaths change the path.
These are full game frames. The HUD, lighting and terrain are part of the
capture. The revised frames are from the final travelling repeat.

| Once-per-second observations | Before | Exposed run | Final travelling repeat |
| --- | ---: | ---: | ---: |
| Animals / visible creatures at 5 s | 22 / 10 | 6 / 3 | 6 / 3 |
| Regional enemies at 150, 151, 165, 180 s | 0, 8, 8, 8 | 1, 1, 2, 3 | 1, 1, 2, 3 |
| Median / peak creatures in view | 16 / 28 | 3 / 8 | 3 / 7 |
| Peak regional population | 48 | 15 | 15 |
| Peak pursuing or fleeing | 11 | 3 | 4 |
| Seconds with at least one pursuit or flight | 174 | 132 | 102 |
| Seconds swimming | 127 | 147 | 110 |
| Generated chunks, cumulative | 122 | 138 | 119 |
| Knockouts | 4 | 3 | 3 |

[One-second observations](field.csv) include player coordinates, in-game
hour, health, hunger, swimming, population, behavior, shots in flight and
streaming. Empty fields indicate metrics absent from the earlier driver.
View counts use the player-centered logical rectangle, a proxy during
camera lag. Actual recruitment uses the terrain camera transform. `alert`
counts creatures with a live pursuit or flight timer. It is not an attack
count. `shared_home` counts animals with another resident from their site.
In the final travelling repeat, 52.1% of animal observations shared a
home, 88.8% of active animal observations had zero steering, and 136
creature-seconds were spent in water. Dormant memory reached the
96-creature limit.

### How the runs were played

Each field run started at noon in a fresh default world and continued for
480 real seconds to 07:12 the next morning. The normal day lasts 600 seconds.
The [field driver](../../../src/debug/capture/field.rs) presses movement,
aim, action, belt and zoom keys. It pauses travel for dusk, tries to eat
from the starter food slot and uses the nearest enemy's position to aim
at close range. It can get stuck or swim until exhausted. These are
automated input runs, with no human playtester. The generator, AI, health,
clock, inventory and damage rules run normally, including ordinary respawn
protection. The driver never creates a creature.

The first attempt at reducing crowds left **94 of 375 travel samples**
empty. Looking ahead and shortening the recruitment interval when moving
reduced that to **58** on the next run. A further run with the expanded
simulation area and interruptible rests had **40**. Those runs each had
three knockouts. The baseline had four, all while swimming. Water,
starvation and attacks can coincide: water at zero HP does not establish
the cause of death.

| Exposed route, 275 s | Repeat in a rock alcove, 155 s |
| --- | --- |
| ![Two HP and no food remaining in the water](exhaustion.png) | ![Player sheltered by a crescent of rock](alcove.png) |

The exposed run reached zero HP at 277, 360 and 419 seconds. The first
two occurred in water. In the first repeat after the daylight fix, the
player passed the shore one pixel further east, got stuck in a rock
alcove and generated only 45 chunks. The player remained at the same
coordinates for 414 of 479 sample intervals. Six enemies were resident
at midnight, but none started a sampled pursuit. This is evidence that
terrain and player movement affect exposure; it is a poor trial of night
travel.

The final travelling repeat returned to the original dusk coordinates,
had 63 empty travel samples and reached zero HP at 321, 389 and 413
seconds. At 389 the player was stationary on land with food remaining
and a pursuing enemy. The other two knockouts occurred while swimming.
The evidence supports a reduction in crowding. A one-seed route with
varying exposure cannot establish a general survival rate.

The CSV labels are `before` (baseline), `early` (first reduced budgets),
`tuned` (forward recruitment), `exposed` (expanded activity and threat
interrupts), `alcove` and `repeat` (final implementation). `camp` and
`hunt` are separately directed keyboard sessions described below.

### Building before dark

In a separate real-time keyboard session I steered to trees, chopped wood,
crafted and placed a workbench, crafted and placed wooden walls, ate an
apple and stayed in the shelter. No materials or creatures were staged.
The temporary input controller only supplied keys. This was a tuning run
before the final rest and dormant-population fixes.

| Workbench | Night | Dawn |
| --- | --- | --- |
| ![Workbench and ingredients at 50 seconds](workbench.png) | ![Walls and bench at 290 seconds](shelter.png) | ![Health and food at 480 seconds](dawn.png) |

At midnight there were six enemies in the region. No pursuit or flight
was sampled at camp. Health remained 10/10; hunger finished at 36/100.
This demonstrates first-night preparation with the starting equipment.
Enemy approach was not guaranteed, so this run alone cannot establish
the protection offered by walls. Separate collision and blast tests cover
that question.

### From mined stone to a working bow

In another fresh world I sent short sequences of normal keyboard actions
in response to the game window captures. Inventory and crafting pause
the simulation as in normal play; the world clock kept running.

| Gathering and fighting | Crafting and firing |
| --- | --- |
| ![Sword crafted from stone and wood](crafted.png) | ![Workbench bow made with cloth from the encounter](craft-bow.png) |
| ![A naturally recruited zombie approaches from the west](encounter.png) | ![Bow ready but exhausted; eight arrows still present](rest.png) |
| ![Cloth and iron in the pack, sword at 33 of 36](spoils.png) | ![First arrow airborne; seven remain](first-shot.png) |

Three stone and three wood yielded the first sword and left one stone
and two wood. A zombie reached the unattended player between inputs.
Five knockouts followed from 238 to 291 seconds, including returns to the
same occupied shore. This is a real risk of keeping enemies alive after
death: the existing five seconds give time to act, and standing still
afterwards is dangerous. The keyboard driver had long gaps between
commands, so this sequence is reported separately from continuous travel.
After attacking in several directions, the sword had 33/36 uses and the
bag contained one cloth and one iron ore. I built a bench, cut more wood,
used the cloth to craft a bow and made eight arrows. An exhausted attempt
left the bow at 32/32 with eight arrows. After resting, the first shot
left 31/32 and seven arrows. The session ended at 8 HP at dawn.

## Population, movement and lifetime

The old scan filled eligible sites together, used a fixed distance to the
player and switched habitats at a clock boundary. That allowed recruitment
in view, synchronized arrivals and abrupt removals. Discarding distant
creatures and clearing the population on death also lost individual damage
and movement state.

- [Population](../../../src/player/gameplay/creatures/population.rs) uses
  logical camera bounds plus 32 pixels at every edge. The initial pass
  allows up to six visible or offscreen animals to establish the scene.
  Newly recruited enemies always start outside that rectangle. Animals
  and enemies also need 72 and 136 pixels of player clearance respectively.
  A resident returning from memory keeps its old location.
- Separate timers vary with population, travel and a seed-derived roll.
  The surface target is nine animals and zero to six enemies according
  to sun altitude. Sky targets four and six; Iron, Gold, Lava and Dungeon
  target seven, nine, ten and twelve enemies. These are recruitment targets:
  previously encountered creatures can take a region over target. At dawn
  idle enemies leave one at a time outside the view. Once the surface
  target reaches zero, dormant surface enemies are discarded.
- A scan runs twice a second and checks at most 128 sites per class,
  with ten candidate cells per site. Signed six-tile sites determine
  species and possible group size: one to three cows or sheep, one or two
  pigs, solitary enemies. Terrain, body clearance, separation, recently
  occupied sites and construction constrain placement. Player builds
  exclude recruitment within four tiles, torches five, lanterns seven.
  This is a placement rule; a roaming enemy can enter the lit area.
- [Movement](../../../src/player/gameplay/creatures/movement.rs) runs within
  288 pixels or the expanded view, including at wide zoom. Animals mix short
  walks with two to 8.3 second rests. A visible enemy within 48 pixels can
  interrupt a rest within about a quarter second. Injury also triggers
  flight. Surface enemies sometimes approach from outside detection
  range, then need sight to engage. Blocked pursuit uses the existing
  bounded local search. Skeletons try to keep firing distance.
- Swimmers slow down, produce wakes and lose the lower part of their sprite
  and land shadow. Calm animals steer toward the last dry point. Knights
  and creepers avoid deep water. Slimes use a separate hop timer, retain
  horizontal facing between jumps and swim without hopping. The old walk
  stride could advance on the wrong part of the jump cycle.
- Hard limits: 48 residents, 96 dormant creatures across layers, 32 shots
  and 512 recent kill entries with 120-second suppression. Dormant creatures
  preserve position, wounds and species; pursuit and fuses reset. Oldest
  entries expire under pressure. Layer changes and respawn clear shots;
  respawn keeps creatures, gear and the existing five seconds of protection.
  Kills and world edits live in the current session. There is no disk save.

### Reference and scope

I inspected the local Minicraft+ source at `65420db4`, particularly
`Level.trySpawn`, `MobAi`, `PassiveMob`, `Slime`, `Skeleton`, `Arrow` and
`Creeper`. Its population pressure, intermittent movement, jump timing,
ranged attacks and fuse warnings informed the design. The Rust rules use
the existing streamed world, per-creature decisions, elapsed seconds,
bounded storage and supplied artwork. The reference checkout is unchanged
and unnecessary at runtime. Java was unavailable, so the comparison is
source-based. No new dependencies, player controls or audio system were
needed.

## Combat and destruction

These images come from the **staged** [combat replay](../../../src/debug/capture/combat.rs).
It positions actors, equips iron gear, changes the clock and uses one HP
for the knockout. It verifies rendering and transactions separately from
the survival runs.

| Before | After |
| --- | --- |
| ![Original sword impact](old-sword.png) | ![Iron mail, sword arc and impact](sword.png) |
| ![Original bow shot](old-bow.png) | ![Lit arrow in flight and shadow](bow.png) |

| Action | Result |
| --- | --- |
| ![Slime airborne at the water's edge](hop.png) | ![Slime and zombie swimming with the player](swimming.png) |
| ![Creeper warning between stone and fence](fuse.png) | ![Light flash, fence salvage, surviving stone and pig](blast.png) |
| ![Return with seven arrows](respawn.png) | ![A swing that misses has an arc without hit debris](miss.png) |
| ![Loot picked up after respawn](collected.png) | ![Inspector with skeleton and shot telemetry](inspector.png) |

**Melee and armor.** Attack visuals remember the weapon and facing at
the start of a swing. A short pixel arc indicates direction even on a
miss. Hit tint, knockback and debris signal contact. The player shader
recolors shirt pixels by armor tier. Existing wear, stamina, repair and
crafting costs remain in force.

**Arrows.** Height follows `6 + 18t − 24t²` pixels over one
second. Ground speeds are 168, 184 and 208 pixels/s for the three bows
and 136 for skeletons. Swept contact checks include sealed diagonal
corners. Collision still uses the ground path, so the visual arc cannot
clear a wall. The actor pool shares the lit sheet, snaps projectile
orientation to eight directions and draws a small shadow below each shot.
Water landings disturb the surface. Ammo is consumed at launch.

**Blasts.** Breaking sight or moving beyond 43 pixels cancels the fuse.
An explosion checks cover before removing any tiles. It can affect the
player within 43 pixels, other creatures within 36 and exposed structures
or vegetation within a 5×5 neighborhood. Fences, doors and torches break
within 34 pixels; wooden walls and floors within 22. Recoverable structures
drop their items. No spare drop slot means the structure stays intact.
Removing a structure can expose its paid floor. Stone walls, storage,
stations, stairs and ore survive. Destroyed plants do not award harvested
resources. Normal stream edits handle reloads and neighboring chunk
margins. One shared light flashes for 0.22 seconds.

## Entities & AI (F9)

With `debug-tools`, press **F9**. **F8** remains assigned to particles.
The panel shows animal and enemy counts and targets, dormant and active
counts, time to the next checks, logical view and the last simulation
duration. Select a creature to inspect its state, health, level, home,
position, steering, facing, water, animation, cooldown and fuse. Enable
the overlay for bodies, selected detection radius, steering and projected
shot paths. Arrow rows include position, velocity, height and lifetime.

Disable recruitment to isolate an encounter. Pause AI and arrows and
advance by 1/60 second per step. The world clock and player still run.
Spawn one of nine species on valid ground, with enemy rank 0–3. Test
creatures give no loot or kill suppression and are excluded from dormant
memory. Removing them also clears their shots. **They can hurt the player
and damage the world.** Removing them does not undo that damage.

![Paused AI after spawning a cow and stepping the skeleton arrow](step.png)

In a separate native check, a temporary driver supplied egui pointer
events. Pause froze the skeleton arrow at x = −85 through the spawn.
Stepping moved it to x = −82 (rounded). Removing the test cow returned
the count from three to two without clearing the skeleton's arrow.

## Measurements

AMD Ryzen 7 5700X, 15.5 GiB RAM, NVIDIA GeForce RTX 5060, driver 620.85.02,
Linux 7.3.10, Bevy 0.20.1, Vulkan. All timings use optimized builds. The
gameplay images and timings use the 1280×720 capture target. The baseline
uses the old simulation with the field input and census instrumentation
added for the comparison.

### Simulation

The default-feature test binaries use the same seed-42 two-chunk field,
fixed 60 Hz input, initial actor positions and collision geometry. The
mixed scene cycles through cow, skeleton, zombie, snake, slime and knight.
The obstacle case starts 48 pursuing zombies on both sides of two walls.
The latter fixture was also added to the baseline test binary. Each sample
averages 16 fresh encounters × 180 ticks. The timer includes vitals and
simulation, with automatic recruitment suppressed, and excludes fixture
construction, rendering and allocation instrumentation.

An initial unpinned 48-actor baseline measured 10.43 µs/tick; repeated
revised measurements varied from 10.22 to 15.31 µs while other builds
and captures ran. For the paired comparison below, both binaries run on
logical CPU 5, in original/revised/revised/original order with seven
samples per invocation. These are medians and observed ranges, without
confidence intervals. [Individual samples](simulation.csv).

| µs/tick, median [min–max] | Original | Revised |
| --- | ---: | ---: |
| Empty | 0.010 [0.010–0.010] | 0.010 [0.010–0.011] |
| 12 mixed | 2.170 [2.167–2.183] | 1.992 [1.974–2.003] |
| 24 mixed | 4.593 [4.576–4.872] | 4.354 [4.330–4.464] |
| 48 mixed | 10.348 [10.262–10.706] | 10.145 [10.066–10.240] |
| 48 behind obstacles | 23.873 [23.723–24.127] | 23.415 [23.392–23.578] |

The dense case still costs over twice as much as the mixed case, mainly
when blocked creatures need detours. The differences between builds at
48 creatures are small enough that scheduling and movement differences
can matter. There is little reason to add a task pool or GPU simulation
at this population limit.

### Native rendering and residency

The layer replay visits Surface → Sky → Surface → Iron → Gold → Lava →
Dungeon and returns via the caves. The camera pauses for 100 samples in
daylight and 100 at night at each of 11 stops, for six laps per invocation.
Timing samples exclude the stair transition itself. The replay seeks the
clock and maintains protection for stable camera positions. It tests the
renderer and streaming independently of the ordinary survival route.

Two runs per build in the same alternating order yielded 26,400 samples
per build. [Per-run and combined timings](layers.csv), in milliseconds:

| Median / p95 | Original | Revised |
| --- | ---: | ---: |
| Frame interval | 1.285 / 1.764 | 1.247 / 1.677 |
| Camera CPU | 0.233 / 0.274 | 0.222 / 0.261 |
| Camera GPU | 0.276 / 0.361 | 0.271 / 0.351 |
| Object shadows GPU | 0.0159 / 0.0184 | 0.0151 / 0.0172 |
| Stair arrival (120 per build) | 4.154 / 5.296 | 4.110 / 5.314 |
| Full residency after stair | 18.251 / 22.677 | 17.977 / 22.676 |

The camera span excludes presentation and readback. Passes overlap and
should not be added. The median population at scene snapshots fell from
33.5 to 9; the capture also changed from BGRA to RGBA. These are end-to-end
scene comparisons. They cannot isolate shader cost or predict vsynced FPS.
The first uncontrolled comparison had a 6.45 ms revised p95 frame interval
during concurrent builds and gameplay. The paired runs above were recorded
separately from those jobs.

In a separate 50-lap soak (500 stair transitions), every return had 25
resident chunks, zero pending tasks, 123 images and 25 of each tracked
chunk material. From laps 10 through 50, ECS entity count ranged from 468
to 471 and process RSS rose from 687.5 to 696.1 MiB. The GPU allocator
reported 52,866,512–52,881,152 bytes in use from a 256 MiB reservation.
These figures cover the whole process and tracked GPU allocations
respectively. The finite run cannot exclude slow leaks.

## Verification

- Formatting and all-target Clippy with warnings denied passed for the
  project matrix. Locked test counts, including the library: **16**
  generator-only, **148** default, **155** with `debug-tools`.
- All 18 opt-in default tests were also exercised separately: ten native
  Vulkan, reflection and ray-query checks, two simulation benchmarks and
  six inventory, crafting, rendering and streaming benchmarks.
- The default release window initialized on Vulkan and was stopped after
  the smoke check. Debug release replays completed for combat, layers,
  movement, building, inventory, construction and the soak. The combat
  replay opens and closes F9. A native pointer replay exercised pause,
  ranges, spawning, stepping and removal. Selection of every species and
  rank combination has not been exercised interactively.
- Regression cases include signed boundaries, daylight and offscreen
  recruitment, dormant eviction, layer return, interruption of rests,
  water contacts, hop phases, arrow sweeps, cooldowns, armor wear, loot
  capacity, wall occlusion, salvage, vegetation and respawn. The full
  equipment progression was not played through in real time.

## Reproduction

Use a fresh output directory for every run:

```sh
cargo build --locked --release --features debug-tools
MINICRAFT_PLAY=field MINICRAFT_CAPTURE=field-run target/release/minicraft-rust-edition > field.log
MINICRAFT_PLAY=combat MINICRAFT_CAPTURE=combat-run target/release/minicraft-rust-edition
MINICRAFT_PLAY=layers MINICRAFT_CAPTURE=layer-run target/release/minicraft-rust-edition > layers.log
MINICRAFT_PLAY=soak MINICRAFT_CAPTURE=soak-run target/release/minicraft-rust-edition > soak.log
cargo test --locked --release -- --ignored --nocapture --test-threads=1 creature_cpu obstacle_cpu
```

Field mode bypasses the fixed-step replay setup, prints `field`,
`activity` and `sample` rows once per second and saves a frame every 15
seconds starting at second five, plus the endpoint. The inspector image
uses an RGBA8 sRGB capture target compatible with egui. The ordinary
window and logical terrain canvas keep their existing formats.
