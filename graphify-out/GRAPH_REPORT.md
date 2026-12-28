# Graph Report - minicraft-rust-edition  (2026-12-28)

## Corpus Check
- 119 files · ~136,373 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 29 file(s) not represented in the graph (top: .wgsl 12, .wesl 10, (none) 4)

## Summary
- 1617 nodes · 3258 edges · 90 communities (72 shown, 18 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 131 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `8d7ab2fc`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- capture.rs
- preview.rs
- Input
- debug/lighting.rs
- Table
- Conditions
- Capacity
- reflection.rs
- GpuSimulation
- src/lighting.rs
- WorldClock
- src/rendering.rs
- world.rs
- Terrain
- console.rs
- landmarks.rs
- control
- rendering/water.rs
- fit_canvas
- dispatch
- Weather
- drawing.rs
- validate.py
- player.rs
- particles.rs
- emit
- panel
- hdr.rs
- world/generation.rs
- generate
- Clouds
- moisture.rs
- Feature
- streaming/tests.rs
- shadows/gpu.rs
- Stream
- memory.rs
- Terrain
- reflection/tests.rs
- SpriteView
- gi.rs
- tools.rs
- Frame
- compress.py
- Lighting
- shadows.rs
- GenerationError
- reflection/gpu.rs
- local.rs
- steps
- update
- spawn
- plant_at
- Shore
- Kind
- compare_visuals.rs
- panel
- Sky
- panel
- ParticleEmission
- create_ripple_map
- mod.rs
- debug.rs
- Sites
- BlockerKind
- install
- cli.py
- overlay
- detect.py
- DebugPlugin
- _compress_file_locked
- Counter
- toggle
- WindSettings
- caveman-explore/tests/skill-file.test.mjs
- file_lock
- caveman-explore/package.json
- caveman-learn/package.json
- _body_candidate_error
- write_bytes_atomic
- interface
- interface
- interface
- interface
- interface
- interface
- minicraft-rust-edition

## God Nodes (most connected - your core abstractions)
1. `Stream` - 38 edges
2. `Clouds` - 35 edges
3. `generate()` - 34 edges
4. `Weather` - 33 edges
5. `Terrain` - 29 edges
6. `Chunk` - 27 edges
7. `WaterSettings` - 25 edges
8. `Sky` - 24 edges
9. `update()` - 24 edges
10. `TerrainCamera` - 23 edges

## Surprising Connections (you probably didn't know these)
- `offscreen_tree_moves_and_disappears()` --calls--> `capture()`  [INFERRED]
  src/rendering/reflection/tests.rs → src/debug/capture.rs
- `only_water_border_layers_mark_land_cutouts()` --calls--> `build_tileset()`  [INFERRED]
  src/rendering/tests.rs → src/rendering/atlas.rs
- `rock_inside_corners_face_outward_and_join_border_shading()` --calls--> `build_tileset()`  [INFERRED]
  src/rendering/tests.rs → src/rendering/atlas.rs
- `generation()` --calls--> `generate()`  [INFERRED]
  benches/generation.rs → src/world/generation.rs
- `main()` --calls--> `generate()`  [INFERRED]
  benches/generation_memory.rs → src/world/generation.rs

## Import Cycles
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting.rs`
- 2-file cycle: `src/lighting/moisture.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/landmarks.rs -> src/world.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs -> src/lighting.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/water.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 4-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/landmarks.rs -> src/world/vegetation.rs -> src/world.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (90 total, 18 thin omitted)

### Community 0 - "capture.rs"
Cohesion: 0.10
Nodes (3): capture(), measure(), setup()

### Community 1 - "preview.rs"
Cohesion: 0.19
Nodes (6): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "Input"
Cohesion: 0.31
Nodes (4): Input, Particle, Spawn, Step

### Community 3 - "debug/lighting.rs"
Cohesion: 0.17
Nodes (8): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), step_world(), StepWorld

### Community 4 - "Table"
Cohesion: 0.17
Nodes (9): Table, .BYTES, .OCCLUDER_BYTES, .OCCLUDER_STRIDE, .ROW_OFFSET, .STRIDE, .SURFACE_BYTES, .SURFACE_STRIDE (+1 more)

### Community 5 - "Conditions"
Cohesion: 0.21
Nodes (8): smoothstep(), Conditions, .CLEAR, Front, Mode, Manual, Natural, TestStorm

### Community 6 - "Capacity"
Cohesion: 0.13
Nodes (9): Capacity, .DEFAULT, .MAX, .MIN, emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping() (+1 more)

### Community 7 - "reflection.rs"
Cohesion: 0.15
Nodes (6): CELL_SIZE, configure(), extract(), SceneInputs, SPAN, WORDS

### Community 8 - "GpuSimulation"
Cohesion: 0.11
Nodes (10): Clock, dispatch(), GpuSimulation, IMPACT_CAPACITY, NANOS_PER_SECOND, RIPPLE_FORMAT, RIPPLE_SIDE, shader() (+2 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.11
Nodes (14): AIR, create_light_map(), extract_sky(), GI_MAPPING, light_data(), LIGHT_TEXELS, LightingTargets, LightMap (+6 more)

### Community 10 - "WorldClock"
Cohesion: 0.21
Nodes (8): diffuse_terms_switch_independently_with_warm_day_and_cool_night(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), rising_and_setting_have_distinct_color_at_equal_elevation(), update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 11 - "src/rendering.rs"
Cohesion: 0.06
Nodes (31): animated_water_layers_match_all_eight_source_frames(), build_tileset(), ChunkRenderer, composite(), decorative_pixels_reuse_existing_opaque_swatches(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel() (+23 more)

### Community 12 - "world.rs"
Cohesion: 0.22
Nodes (9): CHUNK_LIMIT, NOISE_FREQUENCY, Row, SEEDS, SIDE, STRIDE, Surface, VEGETATION_DENSITY (+1 more)

### Community 13 - "Terrain"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "console.rs"
Cohesion: 0.16
Nodes (8): CAPACITY, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES, plugin()

### Community 15 - "landmarks.rs"
Cohesion: 0.24
Nodes (10): candidate(), House, HOUSE_BUFFER, INSET, populate(), regions(), stairs(), village() (+2 more)

### Community 16 - "control"
Cohesion: 0.13
Nodes (4): control(), draw(), Player, Zoom

### Community 17 - "rendering/water.rs"
Cohesion: 0.05
Nodes (31): toggle(), controls(), panel(), reflection_controls(), Mode, Environment, Hardware, Off (+23 more)

### Community 18 - "fit_canvas"
Cohesion: 0.06
Nodes (18): Capture, recent_render_ms(), panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER (+10 more)

### Community 20 - "Weather"
Cohesion: 0.18
Nodes (6): manual_weather_holds_until_natural_weather_resumes(), natural_fronts_vary_by_seed_and_keep_rain_under_clouds(), replay_clears_history_without_moving_the_world_or_changing_effects(), Sample, storm_replay_is_independent_of_frame_grouping_and_pause(), Weather

### Community 21 - "drawing.rs"
Cohesion: 0.06
Nodes (20): ARG_BYTES, atlas(), BATCHES, Bindings, draw(), DrawAssets, Drawing, extract_relief() (+12 more)

### Community 22 - "validate.py"
Cohesion: 0.08
Nodes (24): benchmark_pair(), count_tokens(), main(), print_table(), count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings() (+16 more)

### Community 23 - "player.rs"
Cohesion: 0.30
Nodes (9): fits(), load(), passable(), spawn_waits_for_terrain_and_movement_respects_signed_chunk_edges(), stairs_and_ruin_floors_are_walkable(), TILE, tile_at(), water() (+1 more)

### Community 24 - "particles.rs"
Cohesion: 0.12
Nodes (5): gpu_particle_capacity_replaces_buffers_and_drawing(), HDR, particles_start_enabled_with_default_capacity(), Settings, setup()

### Community 25 - "emit"
Cohesion: 0.15
Nodes (5): daylight(), emit(), extract(), Frame, prepare()

### Community 27 - "hdr.rs"
Cohesion: 0.18
Nodes (5): inspect(), install(), remember(), Source, ParticleView

### Community 28 - "world/generation.rs"
Cohesion: 0.27
Nodes (4): generate_with_neighbors(), Ground, populate_plants(), OCTAVES

### Community 29 - "generate"
Cohesion: 0.06
Nodes (47): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR (+39 more)

### Community 30 - "Clouds"
Cohesion: 0.18
Nodes (7): Clouds, CloudView, Composite, Density, SolarTransmission, mist_phase_survives_signed_rebases_and_wind_toggles(), wind_edits_and_pause_preserve_cloud_displacement()

### Community 31 - "moisture.rs"
Cohesion: 0.13
Nodes (8): CAPACITIES, DT, interception_saturation_hysteresis_and_drainage(), PROFILES, Soil, DT, HZ, STEPS

### Community 32 - "Feature"
Cohesion: 0.12
Nodes (15): Feature, Chest, Plant, RuinFloor, RuinWall, StairsDown, Plant, Birch (+7 more)

### Community 34 - "streaming/tests.rs"
Cohesion: 0.28
Nodes (8): timestamp(), assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 36 - "Stream"
Cohesion: 0.08
Nodes (11): main(), CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, prepare(), PreparedChunk, RADIUS (+3 more)

### Community 37 - "memory.rs"
Cohesion: 0.16
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 39 - "Terrain"
Cohesion: 0.25
Nodes (8): classify(), Terrain, DeepWater, Grass, Rock, Sand, ShallowWater, thresholds_are_lower_inclusive()

### Community 40 - "reflection/tests.rs"
Cohesion: 0.07
Nodes (18): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), compare_cascades_to_reference(), diffuse_source(), integrate() (+10 more)

### Community 41 - "SpriteView"
Cohesion: 0.18
Nodes (11): SpriteView, Albedo, Height, Lit, Mist, Moisture, Normals, Pools (+3 more)

### Community 42 - "gi.rs"
Cohesion: 0.11
Nodes (7): configure(), domain_size(), Frame, LightingTargets<'_>, prepare(), Settings, domain_respects_support_margin_alignment_and_cap()

### Community 43 - "tools.rs"
Cohesion: 0.14
Nodes (9): IMPACT_HEADER, Controls, Measured, Overlay, panel(), Readback, Sample, sample() (+1 more)

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "Lighting"
Cohesion: 0.18
Nodes (8): grade(), HdrView, Bloom, Clipping, Luminance, Off, Split, Lighting

### Community 47 - "shadows.rs"
Cohesion: 0.06
Nodes (26): field_tracks_motion_edges_and_capacity_without_using_render_depth(), FRAME, sheet(), skins(), RIPPLE_USAGE, ASSETS, AssetsData, COUNT (+18 more)

### Community 48 - "GenerationError"
Cohesion: 0.38
Nodes (4): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.15
Nodes (4): dispatch(), PreparedScene, Tracer, vertices()

### Community 50 - "local.rs"
Cohesion: 0.08
Nodes (14): transport_skips_fireflies_and_invalidates_moved_or_disabled_cores(), BLOCKERS, bloom(), Emitter, Field, gather(), install(), LIMIT (+6 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 55 - "Shore"
Cohesion: 0.17
Nodes (6): world_scene(), Proxy, Scene, Shore, exposed_rock_edges_use_neighbors_across_chunk_boundaries(), worker_mask_matches_terrain_at_negative_coordinates()

### Community 56 - "Kind"
Cohesion: 0.22
Nodes (9): Kind, Bank, Birch, Cactus, Fern, Ridge, Rock, Spruce (+1 more)

### Community 57 - "compare_visuals.rs"
Cohesion: 0.43
Nodes (3): compare(), load(), main()

### Community 59 - "Sky"
Cohesion: 0.43
Nodes (3): CelestialLight, Sky, mist_needs_low_light_or_humidity_and_shafts_need_sun()

### Community 63 - "mod.rs"
Cohesion: 0.08
Nodes (12): install(), LightingPlugin, install(), WaterPlugin, CASCADES, floor(), install_lighting(), install_water() (+4 more)

### Community 64 - "debug.rs"
Cohesion: 0.12
Nodes (5): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, draw_chunk_boundaries(), FRAME_HISTORY

### Community 65 - "Sites"
Cohesion: 0.09
Nodes (17): CELLS, GUARD, HYSTERESIS, identity(), mix(), PAGE, Pages, PERIOD (+9 more)

### Community 66 - "BlockerKind"
Cohesion: 0.40
Nodes (3): BlockerKind, Rock, Vegetation

### Community 68 - "install"
Cohesion: 0.25
Nodes (4): install(), install(), install(), install()

### Community 70 - "cli.py"
Cohesion: 0.19
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 71 - "overlay"
Cohesion: 0.15
Nodes (3): mark_view(), overlay(), TerrainCamera

### Community 73 - "detect.py"
Cohesion: 0.17
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

### Community 88 - "WindSettings"
Cohesion: 0.36
Nodes (3): EffectWind, Wind, WindSettings

### Community 98 - "caveman-explore/tests/skill-file.test.mjs"
Cohesion: 0.23
Nodes (3): md, skillFile, skill

### Community 103 - "file_lock"
Cohesion: 0.18
Nodes (4): file_lock(), LockTimeoutError, _try_lock_nonblocking(), _unlock()

### Community 107 - "caveman-explore/package.json"
Cohesion: 0.20
Nodes (9): description, files, license, name, private, scripts, test, type (+1 more)

### Community 108 - "caveman-learn/package.json"
Cohesion: 0.20
Nodes (9): description, files, license, name, private, scripts, test, type (+1 more)

### Community 117 - "_body_candidate_error"
Cohesion: 0.25
Nodes (4): _body_candidate_error(), first_nonblank_line(), _frontmatter_block_count(), _thematic_break_count()

### Community 118 - "write_bytes_atomic"
Cohesion: 0.29
Nodes (3): write_bytes_atomic(), _write_target(), write_text_atomic()

### Community 130 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

### Community 131 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

### Community 132 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

### Community 133 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

### Community 134 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

### Community 135 - "interface"
Cohesion: 0.40
Nodes (4): interface, default_prompt, display_name, short_description

## Knowledge Gaps
- **59 isolated node(s):** `minicraft-rust-edition`, `Off`, `Split`, `Luminance`, `Bloom` (+54 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 640 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stream` connect `Stream` to `capture.rs`, `preview.rs`, `GpuSimulation`, `control`, `player.rs`, `emit`, `generate`, `streaming/tests.rs`, `memory.rs`, `GenerationError`, `panel`, `debug.rs`, `toggle`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `minicraft-rust-edition`, `Off`, `Split` to the rest of the system?**
  _59 weakly-connected nodes found - possible missing edges._
- **Should `capture.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09846153846153846 - nodes in this community are weakly interconnected._
- **Why does `TerrainCamera` connect `overlay` to `capture.rs`, `reflection.rs`, `GpuSimulation`, `src/rendering.rs`, `control`, `fit_canvas`, `player.rs`, `particles.rs`, `emit`, `Stream`, `gi.rs`, `tools.rs`, `Lighting`, `local.rs`, `update`, `panel`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Clouds` (e.g. with `SceneInputs` and `stream_chunks()`) actually correct?**
  _`Clouds` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `Capacity` be split into smaller, more focused modules?**
  _Cohesion score 0.13438735177865613 - nodes in this community are weakly interconnected._