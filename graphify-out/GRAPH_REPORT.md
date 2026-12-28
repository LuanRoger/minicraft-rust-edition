# Graph Report - minicraft-rust-edition  (2026-12-28)

## Corpus Check
- 125 files · ~144,515 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 29 file(s) not represented in the graph (top: .wgsl 12, .wesl 10, (none) 4)

## Summary
- 1805 nodes · 3684 edges · 102 communities (87 shown, 15 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 182 edges (avg confidence: 0.68)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `dd9228e2`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- capture.rs
- preview.rs
- hud.rs
- debug/lighting.rs
- drawing.rs
- record
- Capacity
- reflection.rs
- GpuSimulation
- src/lighting.rs
- WorldClock
- src/rendering.rs
- world.rs
- Terrain
- console.rs
- Terrain
- control
- WaterSettings
- fit_canvas
- dispatch
- Weather
- setup
- validate.py
- rendering/water.rs
- particles.rs
- emit
- panel
- hdr.rs
- gameplay.rs
- generate
- Clouds
- Game
- Feature
- Chunk
- shadows/gpu.rs
- Stream
- memory.rs
- draw
- reflection/tests.rs
- SpriteView
- gi.rs
- tools.rs
- Frame
- compress.py
- panel
- shadows.rs
- GenerationError
- reflection/gpu.rs
- gather
- steps
- update
- spawn
- generation_memory.rs
- world_scene
- Kind
- compare_visuals.rs
- ChunkRenderer
- streaming/tests.rs
- panel
- emission.rs
- local.rs
- mod.rs
- debug.rs
- DrawAssets
- assets.rs
- landmarks.rs
- install
- streaming.rs
- cli.py
- gameplay/tests.rs
- benchmark.py
- detect.py
- .stamp
- atlas.rs
- prelude
- _compress_file_locked
- configure
- LightingPlugin
- Options
- toggle
- rendering/tests.rs
- Visibility
- Input
- Bindings
- WaterPlugin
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
1. `Stream` - 53 edges
2. `Weather` - 39 edges
3. `Clouds` - 35 edges
4. `generate()` - 34 edges
5. `Terrain` - 30 edges
6. `Game` - 29 edges
7. `Player` - 28 edges
8. `Chunk` - 28 edges
9. `WaterSettings` - 25 edges
10. `Sky` - 24 edges

## Surprising Connections (you probably didn't know these)
- `edits_update_live_assets_halos_and_survive_eviction()` --references--> `verify`  [INFERRED]
  src/streaming/tests.rs → .github/workflows/ci.yml
- `generation()` --calls--> `generate()`  [INFERRED]
  benches/generation.rs → src/world/generation.rs
- `main()` --calls--> `generate()`  [INFERRED]
  benches/generation_memory.rs → src/world/generation.rs
- `offscreen_tree_moves_and_disappears()` --calls--> `capture()`  [INFERRED]
  src/rendering/reflection/tests.rs → src/debug/capture.rs
- `only_water_border_layers_mark_land_cutouts()` --calls--> `build_tileset()`  [INFERRED]
  src/rendering/tests.rs → src/rendering/atlas.rs

## Import Cycles
- 2-file cycle: `src/player/gameplay.rs -> src/player/gameplay/effects.rs -> src/player/gameplay.rs`
- 2-file cycle: `src/player/gameplay.rs -> src/player/gameplay/items.rs -> src/player/gameplay.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/lighting/moisture.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/landmarks.rs -> src/world.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs -> src/lighting.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/water.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`

## Communities (102 total, 15 thin omitted)

### Community 0 - "capture.rs"
Cohesion: 0.07
Nodes (9): Capture, capture(), install(), measure(), sample(), setup(), timestamp(), DebugPlugin (+1 more)

### Community 1 - "preview.rs"
Cohesion: 0.22
Nodes (7): Inspector, ChunkKey, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "hud.rs"
Cohesion: 0.06
Nodes (28): FRAME, sheet(), skins(), Art, atlas_rectangles_keep_transparency_and_glyph_shading(), blit(), decode(), DIM (+20 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.16
Nodes (13): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), StepWorld, HdrView (+5 more)

### Community 4 - "drawing.rs"
Cohesion: 0.17
Nodes (4): ARG_BYTES, BATCHES, draw(), QUAD_VERTICES

### Community 5 - "record"
Cohesion: 0.11
Nodes (4): approach(), drive(), record(), Run

### Community 6 - "Capacity"
Cohesion: 0.14
Nodes (9): Capacity, .DEFAULT, .MAX, .MIN, emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping() (+1 more)

### Community 7 - "reflection.rs"
Cohesion: 0.13
Nodes (7): RIPPLE_USAGE, CELL_SIZE, configure(), extract(), SceneInputs, SPAN, WORDS

### Community 8 - "GpuSimulation"
Cohesion: 0.09
Nodes (11): create_ripple_map(), dispatch(), GpuSimulation, IMPACT_CAPACITY, IMPACT_HEADER, NANOS_PER_SECOND, RIPPLE_FORMAT, RIPPLE_SIDE (+3 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.08
Nodes (18): AIR, CONTACT, create_light_map(), extract_sky(), GI_MAPPING, grade(), light_data(), LIGHT_TEXELS (+10 more)

### Community 10 - "WorldClock"
Cohesion: 0.18
Nodes (10): diffuse_terms_switch_independently_with_warm_day_and_cool_night(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), rising_and_setting_have_distinct_color_at_equal_elevation(), Sky, update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), mist_needs_low_light_or_humidity_and_shafts_need_sun() (+2 more)

### Community 11 - "src/rendering.rs"
Cohesion: 0.11
Nodes (17): DETAILS, EXTRA_FRAMES, GRASS, GRID, HALF, LANDMARKS, PLANTS, ROCK (+9 more)

### Community 12 - "world.rs"
Cohesion: 0.15
Nodes (15): CHUNK_LIMIT, Feature, Chest, Plant, RuinFloor, RuinWall, StairsDown, NOISE_FREQUENCY (+7 more)

### Community 13 - "Terrain"
Cohesion: 0.33
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 15 - "Terrain"
Cohesion: 0.15
Nodes (13): classify(), generate_with_neighbors(), Ground, populate_plants(), Terrain, DeepWater, Grass, Rock (+5 more)

### Community 16 - "control"
Cohesion: 0.12
Nodes (13): control(), draw(), fits(), load(), passable(), Player, spawn_waits_for_terrain_and_movement_respects_signed_chunk_edges(), stairs_and_ruin_floors_are_walkable() (+5 more)

### Community 17 - "WaterSettings"
Cohesion: 0.23
Nodes (5): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), replay_rewinds_the_atlas_and_procedural_clock_across_wrap(), Surface, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 18 - "fit_canvas"
Cohesion: 0.06
Nodes (16): recent_render_ms(), panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING (+8 more)

### Community 20 - "Weather"
Cohesion: 0.09
Nodes (16): smoothstep(), Conditions, .CLEAR, DT, Front, manual_weather_holds_until_natural_weather_resumes(), Mode, Manual (+8 more)

### Community 21 - "setup"
Cohesion: 0.21
Nodes (8): atlas(), light_texture(), prepare_sprites(), setup(), shader(), storage(), gpu_compacts_finalizes_and_resets_per_view(), view_layout()

### Community 22 - "validate.py"
Cohesion: 0.09
Nodes (20): count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings(), extract_indented_code_blocks(), extract_inline_codes(), extract_numbers(), extract_paths() (+12 more)

### Community 23 - "rendering/water.rs"
Cohesion: 0.14
Nodes (12): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), sync_surface() (+4 more)

### Community 24 - "particles.rs"
Cohesion: 0.09
Nodes (7): gpu_particle_capacity_replaces_buffers_and_drawing(), HDR, mark_view(), particles_start_enabled_with_default_capacity(), Settings, setup(), TerrainCamera

### Community 25 - "emit"
Cohesion: 0.12
Nodes (7): daylight(), Clock, emit(), extract(), Frame, prepare(), Simulation

### Community 27 - "hdr.rs"
Cohesion: 0.17
Nodes (5): inspect(), install(), remember(), Source, ParticleView

### Community 28 - "gameplay.rs"
Cohesion: 0.10
Nodes (18): Bag, cancelling_a_move_never_removes_the_source_and_swaps_are_atomic(), DURABILITY, Item, Apple, Axe, Cactus, Flower (+10 more)

### Community 29 - "generate"
Cohesion: 0.25
Nodes (14): generate(), changing_noise_parameters_resamples_a_normalized_field(), changing_seed_changes_elevation_but_reclassifying_preserves_it(), chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps(), generation_is_independent_of_order(), overworld_has_stairs_and_chest_bearing_villages(), padding_matches_neighbors_across_both_axes_at_zero(), plants_respect_terrain_and_spacing_including_chunk_edges() (+6 more)

### Community 30 - "Clouds"
Cohesion: 0.18
Nodes (7): Clouds, CloudView, Composite, Density, SolarTransmission, mist_phase_survives_signed_rebases_and_wind_toggles(), wind_edits_and_pause_preserve_cloud_displacement()

### Community 31 - "Game"
Cohesion: 0.14
Nodes (6): Drop, Game, .INTRO, play(), Target, Vitals

### Community 32 - "Feature"
Cohesion: 0.22
Nodes (8): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce

### Community 34 - "Chunk"
Cohesion: 0.13
Nodes (17): packed_slopes_use_neighbor_elevations_across_zero(), signed_detail_placements_are_order_independent_and_clear_of_plants(), all_blob_masks_match_the_original_rock_quadrants(), appearance(), blob(), corner(), material(), NEIGHBORS (+9 more)

### Community 35 - "shadows/gpu.rs"
Cohesion: 0.19
Nodes (3): COUNT, PLAYER, Pass

### Community 36 - "Stream"
Cohesion: 0.11
Nodes (8): main(), install(), prepare(), PreparedChunk, refresh(), Stream, stream_chunks(), WorldConfig

### Community 37 - "memory.rs"
Cohesion: 0.16
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 39 - "draw"
Cohesion: 0.13
Nodes (4): Chip, draw(), Effect, Effects

### Community 40 - "reflection/tests.rs"
Cohesion: 0.07
Nodes (20): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), compare_cascades_to_reference(), diffuse_source(), integrate() (+12 more)

### Community 41 - "SpriteView"
Cohesion: 0.18
Nodes (11): SpriteView, Albedo, Height, Lit, Mist, Moisture, Normals, Pools (+3 more)

### Community 42 - "gi.rs"
Cohesion: 0.14
Nodes (6): domain_size(), Frame, LightingTargets<'_>, prepare(), Settings, domain_respects_support_margin_alignment_and_cap()

### Community 43 - "tools.rs"
Cohesion: 0.09
Nodes (11): Controls, Counter, Measured, Overlay, overlay(), panel(), Readback, Sample (+3 more)

### Community 44 - "Frame"
Cohesion: 0.15
Nodes (5): BlockerKind, Rock, Vegetation, Frame, Params

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "panel"
Cohesion: 0.13
Nodes (9): controls(), panel(), reflection_controls(), WaterView, Composite, Depth, Mask, Normals (+1 more)

### Community 47 - "shadows.rs"
Cohesion: 0.12
Nodes (13): CelestialLight, Definition, default_projection_uses_requested_height(), Frame, horizon_fade_and_caster_caps_are_bounded(), MASK_BYTES, Mode, Off (+5 more)

### Community 48 - "GenerationError"
Cohesion: 0.19
Nodes (8): felling_a_tree_retires_its_emitter_and_impact_surface(), signed_pages_stagger_requests_and_retire_without_warmup_bursts(), sites_are_stable_bounded_and_classified_at_signed_coordinates(), GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, Settings

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.15
Nodes (4): dispatch(), PreparedScene, Tracer, vertices()

### Community 50 - "gather"
Cohesion: 0.18
Nodes (5): bloom(), gather(), LocalLight, player_light(), Settings

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "update"
Cohesion: 0.17
Nodes (5): Proxy, Region, Scene, Shore, update()

### Community 54 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 55 - "world_scene"
Cohesion: 0.15
Nodes (3): world_scene(), Emitter, Field

### Community 56 - "Kind"
Cohesion: 0.22
Nodes (9): Kind, Bank, Birch, Cactus, Fern, Ridge, Rock, Spruce (+1 more)

### Community 57 - "compare_visuals.rs"
Cohesion: 0.43
Nodes (3): compare(), load(), main()

### Community 58 - "ChunkRenderer"
Cohesion: 0.21
Nodes (3): ChunkRenderer, load_tileset(), Tileset

### Community 59 - "streaming/tests.rs"
Cohesion: 0.30
Nodes (9): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), edits_update_live_assets_halos_and_survive_eviction(), rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps(), streaming_app(), streaming_crossings(), update_until() (+1 more)

### Community 61 - "emission.rs"
Cohesion: 0.07
Nodes (24): CELLS, GUARD, HYSTERESIS, identity(), mix(), PAGE, Pages, ParticleEmission (+16 more)

### Community 62 - "local.rs"
Cohesion: 0.18
Nodes (7): BLOCKERS, field_tracks_motion_edges_and_capacity_without_using_render_depth(), install(), LIMIT, startup_does_not_spawn_demo_lights(), STRIDE, TEXELS

### Community 63 - "mod.rs"
Cohesion: 0.19
Nodes (9): CASCADES, floor(), install_lighting(), install_water(), player(), REFLECTION, SHADOWS, terrain() (+1 more)

### Community 64 - "debug.rs"
Cohesion: 0.11
Nodes (6): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, draw_chunk_boundaries(), FRAME_HISTORY, step_world()

### Community 65 - "DrawAssets"
Cohesion: 0.20
Nodes (4): DrawAssets, extract_relief(), ReliefAtlas, ShadowImage

### Community 66 - "assets.rs"
Cohesion: 0.27
Nodes (6): ASSETS, AssetsData, NAMES, PAD, proximity_reaches_across_tile_edges_and_stops_after_four_pixels(), SIDE

### Community 67 - "landmarks.rs"
Cohesion: 0.22
Nodes (10): candidate(), House, HOUSE_BUFFER, INSET, populate(), regions(), stairs(), village() (+2 more)

### Community 68 - "install"
Cohesion: 0.25
Nodes (4): install(), install(), install(), install()

### Community 69 - "streaming.rs"
Cohesion: 0.18
Nodes (5): CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, RADIUS

### Community 70 - "cli.py"
Cohesion: 0.20
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 71 - "gameplay/tests.rs"
Cohesion: 0.35
Nodes (8): abandoned_tool_waits_for_space_and_returns_once_with_its_wear(), cooldown_wrong_tool_and_full_drop_budget_cannot_duplicate_a_harvest(), fixture(), hunger_exhaustion_damage_and_recovery(), interrupted_work_and_death_reset_progress_and_keep_the_bag(), repeated_impacts_and_rebased_wakes_stay_bounded_and_expire(), sprite_pool_reuses_the_peak_without_growing_assets(), worn_tools_need_a_deliberate_repair_and_drop_with_remaining_uses()

### Community 72 - "benchmark.py"
Cohesion: 0.33
Nodes (4): benchmark_pair(), count_tokens(), main(), print_table()

### Community 73 - "detect.py"
Cohesion: 0.18
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 75 - "atlas.rs"
Cohesion: 0.44
Nodes (10): animated_water_layers_match_all_eight_source_frames(), build_tileset(), composite(), decorative_pixels_reuse_existing_opaque_swatches(), sheet!, oriented_sand_matches_every_authored_border_pixel(), layers(), sprite_relief_matches_source_masks_and_world_axes() (+2 more)

### Community 76 - "prelude"
Cohesion: 0.24
Nodes (6): CAPACITIES, DT, interception_saturation_hysteresis_and_drainage(), PROFILES, Soil, HZ

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

### Community 80 - "Options"
Cohesion: 0.22
Nodes (5): Mode, Environment, Hardware, Off, Options

### Community 82 - "rendering/tests.rs"
Cohesion: 0.33
Nodes (8): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), ground_transforms_keep_quadrants_together_and_leave_directional_art_alone(), only_water_border_layers_mark_land_cutouts(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), surface_landmarks_use_their_own_atlas_quadrants(), tile_data()

### Community 84 - "Input"
Cohesion: 0.43
Nodes (4): Input, Particle, Spawn, Step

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
- **71 isolated node(s):** `DeepWater`, `Grass`, `Rock`, `Sand`, `ShallowWater` (+66 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 703 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **15 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stream` connect `Stream` to `capture.rs`, `preview.rs`, `record`, `GpuSimulation`, `control`, `emit`, `Game`, `Chunk`, `memory.rs`, `draw`, `GenerationError`, `streaming/tests.rs`, `panel`, `debug.rs`, `streaming.rs`, `gameplay/tests.rs`, `toggle`?**
  _High betweenness centrality (0.090) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `Stream` (e.g. with `approach()` and `drive()`) actually correct?**
  _`Stream` has 17 INFERRED edges - model-reasoned connections that need verification._
- **What connects `DeepWater`, `Grass`, `Rock` to the rest of the system?**
  _71 weakly-connected nodes found - possible missing edges._
- **Should `capture.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06747638326585695 - nodes in this community are weakly interconnected._
- **Why does `Weather` connect `Weather` to `capture.rs`, `debug/lighting.rs`, `record`, `reflection.rs`, `GpuSimulation`, `src/lighting.rs`, `WorldClock`, `emit`, `gameplay.rs`, `Game`, `draw`, `tools.rs`, `prelude`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Weather` (e.g. with `drive()` and `record()`) actually correct?**
  _`Weather` has 5 INFERRED edges - model-reasoned connections that need verification._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0633879781420765 - nodes in this community are weakly interconnected._