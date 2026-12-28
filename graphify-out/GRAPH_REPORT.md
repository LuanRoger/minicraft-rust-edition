# Graph Report - minicraft-rust-edition  (2026-12-28)

## Corpus Check
- 121 files · ~149,030 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 26 file(s) not represented in the graph (top: .wgsl 12, .wesl 9, (none) 4)

## Summary
- 1657 nodes · 3333 edges · 106 communities (84 shown, 22 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 131 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `36ac91c9`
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
- update
- simulation.rs
- src/lighting.rs
- WorldClock
- src/rendering.rs
- world.rs
- Terrain
- console.rs
- Terrain
- control
- panel
- fit_canvas
- dispatch
- prelude
- drawing.rs
- validate.py
- player.rs
- particles.rs
- prepare
- environment.rs
- hdr.rs
- Chunk
- generate
- Clouds
- DrawAssets
- Feature
- streaming/tests.rs
- .uniform
- Stream
- memory.rs
- reflection.rs
- reflection/tests.rs
- SpriteView
- gi.rs
- tools.rs
- rendering_benchmarks.rs
- compress.py
- generation_memory.rs
- shadows.rs
- GenerationError
- reflection/gpu.rs
- gather
- steps
- WaterSettings
- Frame
- panel
- world_scene
- local.rs
- ChunkRenderer
- streaming.rs
- e0.sh
- panel
- .stamp
- Drawing
- mod.rs
- debug.rs
- Sites
- create_ripple_map
- gi/tests.rs
- install
- environment.sh
- cli.py
- overlay
- benchmark.py
- detect.py
- DebugPlugin
- assets.rs
- read_patch
- _compress_file_locked
- WaterPlugin
- Counter
- atlas.rs
- toggle
- Bindings
- mark_view
- TerrainMaterial
- HdrView
- Frame
- Options
- WindSettings
- panel
- step_world
- BlockerKind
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
3. `Weather` - 35 edges
4. `generate()` - 34 edges
5. `WaterSettings` - 30 edges
6. `Terrain` - 29 edges
7. `Chunk` - 27 edges
8. `TerrainCamera` - 27 edges
9. `Sky` - 25 edges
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
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/lighting/moisture.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/landmarks.rs -> src/world.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 3-file cycle: `src/lighting.rs -> src/lighting/weather.rs -> src/lighting/moisture.rs -> src/lighting.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/water.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 4-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/landmarks.rs -> src/world/vegetation.rs -> src/world.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (106 total, 22 thin omitted)

### Community 0 - "setup"
Cohesion: 0.19
Nodes (8): atlas(), light_texture(), prepare_sprites(), setup(), shader(), storage(), gpu_compacts_finalizes_and_resets_per_view(), view_layout()

### Community 1 - "preview.rs"
Cohesion: 0.21
Nodes (5): draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "particle_baseline.rs"
Cohesion: 0.08
Nodes (12): main(), begin_gpu(), capture(), CHUNKS, end_gpu(), install(), percentiles(), Sample (+4 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.29
Nodes (6): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls()

### Community 4 - "emission.rs"
Cohesion: 0.09
Nodes (18): CELLS, GUARD, HYSTERESIS, PAGE, Pages, PERIOD, STYLES, Table (+10 more)

### Community 5 - "rendering/water.rs"
Cohesion: 0.15
Nodes (10): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), Surface (+2 more)

### Community 6 - "Capacity"
Cohesion: 0.13
Nodes (8): Capacity, .DEFAULT, install(), emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping(), load_surface()

### Community 7 - "update"
Cohesion: 0.13
Nodes (7): Proxy, Region, Scene, Shore, exposed_rock_edges_use_neighbors_across_chunk_boundaries(), worker_mask_matches_terrain_at_negative_coordinates(), update()

### Community 8 - "simulation.rs"
Cohesion: 0.11
Nodes (12): dispatch(), GpuSimulation, IMPACT_CAPACITY, Input, NANOS_PER_SECOND, Particle, RIPPLE_FORMAT, RIPPLE_SIDE (+4 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.10
Nodes (15): AIR, CelestialLight, extract_sky(), GI_MAPPING, grade(), light_data(), LIGHT_TEXELS, Lighting (+7 more)

### Community 10 - "WorldClock"
Cohesion: 0.26
Nodes (7): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), rising_and_setting_have_distinct_color_at_equal_elevation(), update_sky(), WorldClock, wrap_day()

### Community 11 - "src/rendering.rs"
Cohesion: 0.11
Nodes (17): DETAILS, EXTRA_FRAMES, GRASS, GRID, HALF, LANDMARKS, PLANTS, ROCK (+9 more)

### Community 12 - "world.rs"
Cohesion: 0.21
Nodes (9): CHUNK_LIMIT, NOISE_FREQUENCY, OCTAVES, SEEDS, SIDE, STRIDE, Surface, VEGETATION_DENSITY (+1 more)

### Community 13 - "Terrain"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "console.rs"
Cohesion: 0.14
Nodes (9): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+1 more)

### Community 15 - "Terrain"
Cohesion: 0.12
Nodes (23): classify(), generate_with_neighbors(), Ground, populate_plants(), candidate(), House, HOUSE_BUFFER, INSET (+15 more)

### Community 16 - "control"
Cohesion: 0.14
Nodes (3): control(), draw(), spawn()

### Community 17 - "panel"
Cohesion: 0.07
Nodes (12): metric(), panel(), toggle(), controls(), panel(), reflection_controls(), WaterView, Composite (+4 more)

### Community 18 - "fit_canvas"
Cohesion: 0.06
Nodes (14): panel(), fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget, grid_layout() (+6 more)

### Community 20 - "prelude"
Cohesion: 0.07
Nodes (23): CAPACITIES, DT, interception_saturation_hysteresis_and_drainage(), PROFILES, Soil, smoothstep(), Conditions, .CLEAR (+15 more)

### Community 21 - "drawing.rs"
Cohesion: 0.20
Nodes (4): ARG_BYTES, BATCHES, draw(), QUAD_VERTICES

### Community 22 - "validate.py"
Cohesion: 0.09
Nodes (20): count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings(), extract_indented_code_blocks(), extract_inline_codes(), extract_numbers(), extract_paths() (+12 more)

### Community 23 - "player.rs"
Cohesion: 0.30
Nodes (10): fits(), load(), passable(), Player, spawn_waits_for_terrain_and_movement_respects_signed_chunk_edges(), stairs_and_ruin_floors_are_walkable(), TILE, tile_at() (+2 more)

### Community 24 - "particles.rs"
Cohesion: 0.16
Nodes (5): HDR, options(), particles_start_enabled_with_rain_off(), Settings, setup()

### Community 25 - "prepare"
Cohesion: 0.12
Nodes (7): daylight(), Clock, emit(), extract(), Frame, prepare(), Simulation

### Community 26 - "environment.rs"
Cohesion: 0.09
Nodes (13): Capture, capture(), effects(), install(), Probe, probe(), read_probe(), report_device() (+5 more)

### Community 27 - "hdr.rs"
Cohesion: 0.18
Nodes (5): inspect(), install(), remember(), Source, ParticleView

### Community 28 - "Chunk"
Cohesion: 0.16
Nodes (17): packed_slopes_use_neighbor_elevations_across_zero(), signed_detail_placements_are_order_independent_and_clear_of_plants(), all_blob_masks_match_the_original_rock_quadrants(), appearance(), blob(), material(), mist_corner(), mist_corner_samples_match_across_signed_chunk_edges() (+9 more)

### Community 29 - "generate"
Cohesion: 0.15
Nodes (23): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), ground_transforms_keep_quadrants_together_and_leave_directional_art_alone(), only_water_border_layers_mark_land_cutouts(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), surface_landmarks_use_their_own_atlas_quadrants(), tile_data() (+15 more)

### Community 30 - "Clouds"
Cohesion: 0.17
Nodes (7): Clouds, CloudView, Composite, Density, SolarTransmission, mist_phase_survives_signed_rebases_and_wind_toggles(), wind_edits_and_pause_preserve_cloud_displacement()

### Community 31 - "DrawAssets"
Cohesion: 0.20
Nodes (4): DrawAssets, extract_relief(), ReliefAtlas, ShadowImage

### Community 32 - "Feature"
Cohesion: 0.12
Nodes (15): Feature, Chest, Plant, RuinFloor, RuinWall, StairsDown, Plant, Birch (+7 more)

### Community 34 - "streaming/tests.rs"
Cohesion: 0.32
Nodes (7): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 35 - ".uniform"
Cohesion: 0.23
Nodes (5): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), replay_rewinds_the_atlas_and_procedural_clock_across_wrap(), sync_surface(), waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 36 - "Stream"
Cohesion: 0.13
Nodes (6): Inspector, prepare(), PreparedChunk, Stream, stream_chunks(), WorldConfig

### Community 37 - "memory.rs"
Cohesion: 0.16
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 39 - "reflection.rs"
Cohesion: 0.15
Nodes (6): CELL_SIZE, configure(), extract(), SceneInputs, SPAN, WORDS

### Community 41 - "SpriteView"
Cohesion: 0.17
Nodes (12): SpriteView, Albedo, Height, Lit, Mist, Moisture, Normals, Pools (+4 more)

### Community 42 - "gi.rs"
Cohesion: 0.11
Nodes (8): configure(), domain_size(), Frame, install(), prepare(), Settings, Targets, domain_respects_support_margin_alignment_and_cap()

### Community 43 - "tools.rs"
Cohesion: 0.17
Nodes (6): IMPACT_HEADER, Measured, Readback, Sample, sample(), Snapshot

### Community 44 - "rendering_benchmarks.rs"
Cohesion: 0.19
Nodes (10): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), chunk_fixture(), rendering_cpu_baseline(), rendering_upload_baseline() (+2 more)

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 47 - "shadows.rs"
Cohesion: 0.11
Nodes (11): FRAME, sheet(), RIPPLE_USAGE, Definition, default_projection_uses_requested_height(), MASK_BYTES, Mode, Off (+3 more)

### Community 48 - "GenerationError"
Cohesion: 0.38
Nodes (4): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.07
Nodes (14): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+6 more)

### Community 50 - "gather"
Cohesion: 0.20
Nodes (4): bloom(), gather(), Settings, TerrainCamera

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "WaterSettings"
Cohesion: 0.21
Nodes (4): move_lantern(), Scene, stage(), WaterSettings

### Community 53 - "Frame"
Cohesion: 0.17
Nodes (6): field_tracks_motion_edges_and_capacity_without_using_render_depth(), Frame, horizon_fade_and_caster_caps_are_bounded(), Params, Shape, source()

### Community 55 - "world_scene"
Cohesion: 0.15
Nodes (3): world_scene(), Emitter, Field

### Community 56 - "local.rs"
Cohesion: 0.12
Nodes (8): LightingPlugin, BLOCKERS, install(), LIMIT, LocalLight, startup_does_not_spawn_demo_lights(), STRIDE, TEXELS

### Community 57 - "ChunkRenderer"
Cohesion: 0.21
Nodes (3): ChunkRenderer, load_tileset(), Tileset

### Community 58 - "streaming.rs"
Cohesion: 0.18
Nodes (5): CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, RADIUS

### Community 63 - "mod.rs"
Cohesion: 0.21
Nodes (7): CASCADES, floor(), install_lighting(), install_water(), REFLECTION, SHADOWS, terrain()

### Community 64 - "debug.rs"
Cohesion: 0.12
Nodes (6): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, draw_chunk_boundaries(), FRAME_HISTORY, recent_render_ms()

### Community 65 - "Sites"
Cohesion: 0.13
Nodes (8): identity(), mix(), ParticleEmission, Site, Sites, signed_pages_stagger_requests_and_retire_without_warmup_bursts(), sites_are_stable_bounded_and_classified_at_signed_coordinates(), Settings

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

### Community 71 - "overlay"
Cohesion: 0.18
Nodes (3): Controls, Overlay, overlay()

### Community 72 - "benchmark.py"
Cohesion: 0.33
Nodes (4): benchmark_pair(), count_tokens(), main(), print_table()

### Community 73 - "detect.py"
Cohesion: 0.18
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 75 - "assets.rs"
Cohesion: 0.21
Nodes (7): ASSETS, AssetsData, COUNT, NAMES, PAD, proximity_reaches_across_tile_edges_and_stops_after_four_pixels(), SIDE

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

### Community 80 - "atlas.rs"
Cohesion: 0.44
Nodes (10): animated_water_layers_match_all_eight_source_frames(), build_tileset(), composite(), decorative_pixels_reuse_existing_opaque_swatches(), sheet!, oriented_sand_matches_every_authored_border_pixel(), layers(), sprite_relief_matches_source_masks_and_world_axes() (+2 more)

### Community 84 - "TerrainMaterial"
Cohesion: 0.22
Nodes (3): create_light_map(), LightMap, TerrainMaterial

### Community 85 - "HdrView"
Cohesion: 0.33
Nodes (6): HdrView, Bloom, Clipping, Luminance, Off, Split

### Community 87 - "Options"
Cohesion: 0.25
Nodes (5): Mode, Environment, Hardware, Off, Options

### Community 88 - "WindSettings"
Cohesion: 0.36
Nodes (3): EffectWind, Wind, WindSettings

### Community 91 - "BlockerKind"
Cohesion: 0.40
Nodes (3): BlockerKind, Rock, Vegetation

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
- **60 isolated node(s):** `Manual`, `TestStorm`, `minicraft-rust-edition`, `Environment`, `Hardware` (+55 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 656 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **22 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `gather` to `particle_baseline.rs`, `update`, `simulation.rs`, `src/lighting.rs`, `src/rendering.rs`, `control`, `fit_canvas`, `player.rs`, `particles.rs`, `prepare`, `environment.rs`, `Stream`, `reflection.rs`, `gi.rs`, `tools.rs`, `WaterSettings`, `local.rs`, `panel`, `overlay`, `mark_view`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Manual`, `TestStorm`, `minicraft-rust-edition` to the rest of the system?**
  _60 weakly-connected nodes found - possible missing edges._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08172043010752689 - nodes in this community are weakly interconnected._
- **Why does `Stream` connect `Stream` to `preview.rs`, `particle_baseline.rs`, `simulation.rs`, `control`, `player.rs`, `prepare`, `environment.rs`, `Chunk`, `streaming/tests.rs`, `memory.rs`, `GenerationError`, `WaterSettings`, `streaming.rs`, `panel`, `debug.rs`, `toggle`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Clouds` (e.g. with `SceneInputs` and `stream_chunks()`) actually correct?**
  _`Clouds` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `emission.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08547008547008547 - nodes in this community are weakly interconnected._