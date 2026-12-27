# Graph Report - minicraft-rust-edition  (2026-12-26)

## Corpus Check
- 120 files · ~147,044 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 26 file(s) not represented in the graph (top: .wgsl 12, .wesl 9, (none) 4)

## Summary
- 1610 nodes · 3239 edges · 108 communities (82 shown, 26 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 119 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a7fa94d8`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- setup
- preview.rs
- particle_baseline.rs
- debug/lighting.rs
- emission.rs
- rendering/water.rs
- Capacity
- generation_memory.rs
- simulation.rs
- src/lighting.rs
- WorldClock
- ChunkRenderer
- world.rs
- Terrain
- console.rs
- world/generation.rs
- reflection.rs
- panel
- presentation.rs
- dispatch
- Weather
- drawing.rs
- validate.py
- Clouds
- particles.rs
- prepare
- environment.rs
- hdr.rs
- shadows/gpu.rs
- generate
- LightingPlugin
- streaming/tests.rs
- Chunk
- Stream
- .uniform
- player.rs
- memory.rs
- update
- reflection/tests.rs
- SpriteView
- gi.rs
- tools.rs
- rendering_benchmarks.rs
- compress.py
- Scene
- shadows.rs
- GenerationError
- reflection/gpu.rs
- gather
- steps
- Table
- assets.rs
- panel
- Options
- world_scene
- Frame
- DrawAssets
- e0.sh
- BlockerKind
- moisture.rs
- Kind
- mod.rs
- debug.rs
- Sites
- WindSettings
- gi/tests.rs
- install
- environment.sh
- cli.py
- overlay
- Atlas
- detect.py
- DebugPlugin
- prelude
- read_patch
- _compress_file_locked
- src/rendering.rs
- Counter
- panel
- toggle
- panel
- atlas.rs
- Shore
- HdrView
- WaterView
- Drawing
- benchmark.py
- create_ripple_map
- Bindings
- SceneInputs
- spawn
- mark_view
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
1. `Stream` - 40 edges
2. `Clouds` - 37 edges
3. `Weather` - 31 edges
4. `WaterSettings` - 30 edges
5. `generate()` - 30 edges
6. `Chunk` - 27 edges
7. `TerrainCamera` - 27 edges
8. `Sky` - 26 edges
9. `Terrain` - 25 edges
10. `update()` - 25 edges

## Surprising Connections (you probably didn't know these)
- `generation()` --calls--> `generate()`  [INFERRED]
  benches/generation.rs → src/world/generation.rs
- `main()` --calls--> `generate()`  [INFERRED]
  benches/generation_memory.rs → src/world/generation.rs
- `only_water_border_layers_mark_land_cutouts()` --calls--> `build_tileset()`  [INFERRED]
  src/rendering/tests.rs → src/rendering/atlas.rs
- `rock_inside_corners_face_outward_and_join_border_shading()` --calls--> `build_tileset()`  [INFERRED]
  src/rendering/tests.rs → src/rendering/atlas.rs
- `rendering_heap_baseline()` --calls--> `snapshot_fixture()`  [INFERRED]
  benches/rendering_memory.rs → src/lighting/gi/benchmark.rs

## Import Cycles
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/lighting/moisture.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs -> src/lighting.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/water.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (108 total, 26 thin omitted)

### Community 0 - "setup"
Cohesion: 0.19
Nodes (8): atlas(), light_texture(), prepare_sprites(), setup(), shader(), storage(), gpu_compacts_finalizes_and_resets_per_view(), view_layout()

### Community 1 - "preview.rs"
Cohesion: 0.21
Nodes (6): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "particle_baseline.rs"
Cohesion: 0.09
Nodes (11): main(), begin_gpu(), capture(), CHUNKS, end_gpu(), install(), percentiles(), Sample (+3 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.17
Nodes (8): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), step_world(), StepWorld

### Community 4 - "emission.rs"
Cohesion: 0.12
Nodes (13): CELLS, GUARD, HYSTERESIS, mix(), PAGE, Pages, PERIOD, Site (+5 more)

### Community 5 - "rendering/water.rs"
Cohesion: 0.21
Nodes (11): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), water_image() (+3 more)

### Community 6 - "Capacity"
Cohesion: 0.13
Nodes (8): Capacity, .DEFAULT, install(), emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping(), load_surface()

### Community 7 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 8 - "simulation.rs"
Cohesion: 0.09
Nodes (13): dispatch(), GpuSimulation, IMPACT_CAPACITY, IMPACT_HEADER, Input, NANOS_PER_SECOND, Particle, RIPPLE_FORMAT (+5 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.08
Nodes (17): AIR, CelestialLight, create_light_map(), extract_sky(), GI_MAPPING, grade(), light_data(), LIGHT_TEXELS (+9 more)

### Community 10 - "WorldClock"
Cohesion: 0.20
Nodes (8): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), rising_and_setting_have_distinct_color_at_equal_elevation(), update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 11 - "ChunkRenderer"
Cohesion: 0.21
Nodes (3): ChunkRenderer, load_tileset(), Tileset

### Community 12 - "world.rs"
Cohesion: 0.12
Nodes (16): CHUNK_LIMIT, NOISE_FREQUENCY, Plant, Birch, Cactus, Daisy, Fern, Oak (+8 more)

### Community 13 - "Terrain"
Cohesion: 0.38
Nodes (9): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+1 more)

### Community 14 - "console.rs"
Cohesion: 0.12
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 15 - "world/generation.rs"
Cohesion: 0.13
Nodes (14): classify(), generate_with_neighbors(), Ground, populate(), OCTAVES, SIDE, Terrain, DeepWater (+6 more)

### Community 16 - "reflection.rs"
Cohesion: 0.18
Nodes (6): POSES, sheet(), CELL_SIZE, configure(), SPAN, WORDS

### Community 17 - "panel"
Cohesion: 0.18
Nodes (3): controls(), panel(), reflection_controls()

### Community 18 - "presentation.rs"
Cohesion: 0.06
Nodes (16): recent_render_ms(), panel(), RIPPLE_USAGE, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING (+8 more)

### Community 20 - "Weather"
Cohesion: 0.15
Nodes (9): smoothstep(), Conditions, DT, mist_needs_low_light_or_humidity_and_shafts_need_sun(), replay_clears_history_without_moving_the_world_or_changing_effects(), Sample, STEPS, storm_replay_is_independent_of_frame_grouping_and_pause() (+1 more)

### Community 21 - "drawing.rs"
Cohesion: 0.18
Nodes (4): ARG_BYTES, BATCHES, draw(), QUAD_VERTICES

### Community 22 - "validate.py"
Cohesion: 0.09
Nodes (20): count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings(), extract_indented_code_blocks(), extract_inline_codes(), extract_numbers(), extract_paths() (+12 more)

### Community 23 - "Clouds"
Cohesion: 0.16
Nodes (7): Clouds, CloudView, Composite, Density, SolarTransmission, mist_phase_survives_signed_rebases_and_wind_toggles(), wind_edits_and_pause_preserve_cloud_displacement()

### Community 24 - "particles.rs"
Cohesion: 0.13
Nodes (5): HDR, options(), particles_start_enabled_with_rain_off(), Settings, setup()

### Community 25 - "prepare"
Cohesion: 0.12
Nodes (6): daylight(), Clock, emit(), extract(), prepare(), Simulation

### Community 26 - "environment.rs"
Cohesion: 0.09
Nodes (13): Capture, capture(), effects(), install(), Probe, probe(), read_probe(), report_device() (+5 more)

### Community 27 - "hdr.rs"
Cohesion: 0.22
Nodes (4): inspect(), remember(), Source, ParticleView

### Community 29 - "generate"
Cohesion: 0.17
Nodes (21): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), ground_transforms_keep_quadrants_together_and_leave_directional_art_alone(), only_water_border_layers_mark_land_cutouts(), packed_slopes_use_neighbor_elevations_across_zero(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), signed_detail_placements_are_order_independent_and_clear_of_plants() (+13 more)

### Community 31 - "streaming/tests.rs"
Cohesion: 0.32
Nodes (7): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 32 - "Chunk"
Cohesion: 0.17
Nodes (15): all_blob_masks_match_the_original_rock_quadrants(), appearance(), blob(), material(), mist_corner(), mist_corner_samples_match_across_signed_chunk_edges(), NEIGHBORS, quadrant() (+7 more)

### Community 34 - "Stream"
Cohesion: 0.14
Nodes (5): prepare(), PreparedChunk, Stream, stream_chunks(), WorldConfig

### Community 35 - ".uniform"
Cohesion: 0.17
Nodes (7): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), replay_rewinds_the_atlas_and_procedural_clock_across_wrap(), Surface, sync_surface(), WaterSettings, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 36 - "player.rs"
Cohesion: 0.16
Nodes (12): control(), draw(), fits(), load(), passable(), Player, spawn_waits_for_terrain_and_movement_respects_signed_chunk_edges(), TILE (+4 more)

### Community 40 - "reflection/tests.rs"
Cohesion: 0.16
Nodes (4): exposed_rock_edges_use_neighbors_across_chunk_boundaries(), night_sites_follow_the_shore_across_origin_changes(), worker_mask_matches_terrain_at_negative_coordinates(), RESULT_BYTES

### Community 41 - "SpriteView"
Cohesion: 0.17
Nodes (12): SpriteView, Albedo, Height, Lit, Mist, Moisture, Normals, Pools (+4 more)

### Community 42 - "gi.rs"
Cohesion: 0.12
Nodes (7): configure(), domain_size(), Frame, prepare(), Settings, Targets, domain_respects_support_margin_alignment_and_cap()

### Community 43 - "tools.rs"
Cohesion: 0.23
Nodes (6): Measured, Overlay, Readback, Sample, sample(), Snapshot

### Community 44 - "rendering_benchmarks.rs"
Cohesion: 0.19
Nodes (10): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), chunk_fixture(), rendering_cpu_baseline(), rendering_upload_baseline() (+2 more)

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "Scene"
Cohesion: 0.21
Nodes (4): move_lantern(), Scene, Site, stage()

### Community 47 - "shadows.rs"
Cohesion: 0.13
Nodes (13): Definition, default_projection_uses_requested_height(), Frame, horizon_fade_and_caster_caps_are_bounded(), MASK_BYTES, Mode, Off, Projected (+5 more)

### Community 48 - "GenerationError"
Cohesion: 0.32
Nodes (5): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, Settings

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.14
Nodes (5): dispatch(), PreparedScene, Tracer, vertices(), offscreen_tree_moves_and_disappears()

### Community 50 - "gather"
Cohesion: 0.16
Nodes (5): bloom(), gather(), LocalLight, Settings, TerrainCamera

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "Table"
Cohesion: 0.17
Nodes (9): Table, .BYTES, .OCCLUDER_BYTES, .OCCLUDER_STRIDE, .ROW_OFFSET, .STRIDE, .SURFACE_BYTES, .SURFACE_STRIDE (+1 more)

### Community 53 - "assets.rs"
Cohesion: 0.27
Nodes (6): ASSETS, AssetsData, NAMES, PAD, proximity_reaches_across_tile_edges_and_stops_after_four_pixels(), SIDE

### Community 55 - "Options"
Cohesion: 0.25
Nodes (5): Mode, Environment, Hardware, Off, Options

### Community 56 - "world_scene"
Cohesion: 0.09
Nodes (10): world_scene(), BLOCKERS, Emitter, Field, field_tracks_motion_edges_and_capacity_without_using_render_depth(), install(), LIMIT, startup_does_not_spawn_demo_lights() (+2 more)

### Community 58 - "DrawAssets"
Cohesion: 0.20
Nodes (4): DrawAssets, extract_relief(), ReliefAtlas, ShadowImage

### Community 60 - "BlockerKind"
Cohesion: 0.67
Nodes (3): BlockerKind, Rock, Vegetation

### Community 61 - "moisture.rs"
Cohesion: 0.27
Nodes (6): CAPACITIES, DT, interception_saturation_hysteresis_and_drainage(), PROFILES, Soil, HZ

### Community 62 - "Kind"
Cohesion: 0.22
Nodes (9): Kind, Bank, Birch, Cactus, Fern, Ridge, Rock, Spruce (+1 more)

### Community 63 - "mod.rs"
Cohesion: 0.13
Nodes (8): install(), CASCADES, floor(), install_lighting(), install_water(), REFLECTION, SHADOWS, terrain()

### Community 64 - "debug.rs"
Cohesion: 0.12
Nodes (5): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, draw_chunk_boundaries(), FRAME_HISTORY

### Community 65 - "Sites"
Cohesion: 0.17
Nodes (5): identity(), ParticleEmission, Sites, signed_pages_stagger_requests_and_retire_without_warmup_bursts(), sites_are_stable_bounded_and_classified_at_signed_coordinates()

### Community 66 - "WindSettings"
Cohesion: 0.36
Nodes (3): EffectWind, Wind, WindSettings

### Community 67 - "gi/tests.rs"
Cohesion: 0.36
Nodes (6): compare_cascades_to_reference(), diffuse_source(), integrate(), reference_blocks_direct_light_and_reflects_color(), reference_scene(), transport_skips_fireflies_and_invalidates_moved_or_disabled_cores()

### Community 68 - "install"
Cohesion: 0.33
Nodes (3): install(), install(), install()

### Community 69 - "environment.sh"
Cohesion: 0.57
Nodes (6): capture(), different(), equal(), mean(), environment.sh script, states()

### Community 70 - "cli.py"
Cohesion: 0.20
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 73 - "detect.py"
Cohesion: 0.18
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 75 - "prelude"
Cohesion: 0.20
Nodes (4): CHUNK_SIZE, CAPACITY, MAX_PENDING, RADIUS

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

### Community 78 - "src/rendering.rs"
Cohesion: 0.10
Nodes (18): CHUNK_TILE_TEXTURE, DETAILS, EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK (+10 more)

### Community 83 - "atlas.rs"
Cohesion: 0.49
Nodes (9): animated_water_layers_match_all_eight_source_frames(), build_tileset(), composite(), decorative_pixels_reuse_existing_opaque_swatches(), sheet!, oriented_sand_matches_every_authored_border_pixel(), layers(), sprite_relief_matches_source_masks_and_world_axes() (+1 more)

### Community 84 - "Shore"
Cohesion: 0.39
Nodes (3): Proxy, Scene, Shore

### Community 85 - "HdrView"
Cohesion: 0.33
Nodes (6): HdrView, Bloom, Clipping, Luminance, Off, Split

### Community 86 - "WaterView"
Cohesion: 0.33
Nodes (6): WaterView, Composite, Depth, Mask, Normals, Shore

### Community 88 - "benchmark.py"
Cohesion: 0.33
Nodes (4): benchmark_pair(), count_tokens(), main(), print_table()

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
- **53 isolated node(s):** `Composite`, `Density`, `SolarTransmission`, `Birch`, `Cactus` (+48 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 632 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **26 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stream` connect `Stream` to `preview.rs`, `particle_baseline.rs`, `simulation.rs`, `prepare`, `environment.rs`, `streaming/tests.rs`, `Chunk`, `player.rs`, `memory.rs`, `Scene`, `GenerationError`, `debug.rs`, `prelude`, `toggle`, `panel`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Composite`, `Density`, `SolarTransmission` to the rest of the system?**
  _53 weakly-connected nodes found - possible missing edges._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08994708994708994 - nodes in this community are weakly interconnected._
- **Why does `TerrainCamera` connect `gather` to `particle_baseline.rs`, `simulation.rs`, `src/lighting.rs`, `reflection.rs`, `presentation.rs`, `particles.rs`, `prepare`, `environment.rs`, `Stream`, `player.rs`, `update`, `gi.rs`, `tools.rs`, `Scene`, `world_scene`, `overlay`, `src/rendering.rs`, `panel`, `mark_view`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Clouds` (e.g. with `SceneInputs` and `stream_chunks()`) actually correct?**
  _`Clouds` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `emission.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12121212121212122 - nodes in this community are weakly interconnected._