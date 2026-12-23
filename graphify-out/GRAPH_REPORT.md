# Graph Report - minicraft-rust-edition  (2026-12-23)

## Corpus Check
- 111 files · ~120,846 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .wgsl 11, .wesl 6, (none) 4)

## Summary
- 1343 nodes · 2551 edges · 79 communities (65 shown, 14 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 85 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `bab41a9c`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- wind.rs
- preview.rs
- particle_baseline.rs
- debug/lighting.rs
- emission.rs
- rendering/water.rs
- Capacity
- generation_memory.rs
- emit
- src/lighting.rs
- WorldClock
- setup
- world.rs
- Terrain
- drawing.rs
- world/generation.rs
- update
- atlas.rs
- Plant
- SpriteView
- prelude
- local.rs
- validate.py
- Clouds
- particles.rs
- src/lighting.rs
- Options
- presentation.rs
- gather
- generate
- LightingPlugin
- transitions.rs
- simulation.rs
- Stream
- streaming/tests.rs
- wind.rs
- memory.rs
- WaterSettings
- rendering_benchmarks.rs
- Frame
- gi.rs
- Sites
- reflection.rs
- compress.py
- console.rs
- panel
- install
- reflection/gpu.rs
- mark_view
- steps
- move_camera
- shadows.rs
- WaterPlugin
- dispatch
- BlockerKind
- world_scene
- debug.rs
- cli.py
- detect.py
- _compress_file_locked
- panel
- panel
- caveman-explore/tests/skill-file.test.mjs
- file_lock
- caveman-explore/package.json
- caveman-learn/package.json
- _body_candidate_error
- write_bytes_atomic
- src/rendering.rs
- interface
- interface
- interface
- interface
- interface
- interface
- minicraft-rust-edition

## God Nodes (most connected - your core abstractions)
1. `Stream` - 29 edges
2. `generate()` - 27 edges
3. `Terrain` - 24 edges
4. `update()` - 23 edges
5. `Chunk` - 23 edges
6. `_compress_file_locked()` - 21 edges
7. `WaterSettings` - 20 edges
8. `Clouds` - 20 edges
9. `TerrainCamera` - 20 edges
10. `prepare()` - 20 edges

## Surprising Connections (you probably didn't know these)
- `generation()` --calls--> `generate()`  [INFERRED]
  benches/generation.rs → src/world/generation.rs
- `main()` --calls--> `generate()`  [INFERRED]
  benches/generation_memory.rs → src/world/generation.rs
- `rendering_heap_baseline()` --calls--> `snapshot_fixture()`  [INFERRED]
  benches/rendering_memory.rs → src/lighting/gi/benchmark.rs
- `rendering_heap_baseline()` --calls--> `scene_bytes()`  [INFERRED]
  benches/rendering_memory.rs → src/lighting/gi/gpu.rs
- `setup()` --references--> `UseField`  [INFERRED]
  src/rendering/particles.rs → src/rendering/particles/wind.rs

## Import Cycles
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`

## Communities (79 total, 14 thin omitted)

### Community 1 - "preview.rs"
Cohesion: 0.23
Nodes (6): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "particle_baseline.rs"
Cohesion: 0.09
Nodes (11): main(), capture(), CHUNKS, install(), percentiles(), Sample, SAMPLE, Scene (+3 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.23
Nodes (6): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls()

### Community 4 - "emission.rs"
Cohesion: 0.10
Nodes (16): CELLS, GUARD, HYSTERESIS, mix(), PAGE, Pages, ParticleEmission, PERIOD (+8 more)

### Community 5 - "rendering/water.rs"
Cohesion: 0.21
Nodes (11): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), water_image() (+3 more)

### Community 6 - "Capacity"
Cohesion: 0.12
Nodes (7): Capacity, .DEFAULT, install(), shader(), emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping()

### Community 7 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 8 - "emit"
Cohesion: 0.11
Nodes (6): Clock, emit(), extract(), Frame, prepare(), Simulation

### Community 9 - "src/lighting.rs"
Cohesion: 0.15
Nodes (8): extract_sky(), light_data(), Lighting, Field, ShadowMapping, Sky, smoothstep(), upload()

### Community 10 - "WorldClock"
Cohesion: 0.22
Nodes (6): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), update_sky(), WorldClock, wrap_day()

### Community 11 - "setup"
Cohesion: 0.17
Nodes (4): dispatch_spike(), ParticleDraw, setup(), SpikeCompute

### Community 12 - "world.rs"
Cohesion: 0.15
Nodes (11): CHUNK_LIMIT, GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, NOISE_FREQUENCY, SEEDS, Settings (+3 more)

### Community 13 - "Terrain"
Cohesion: 0.33
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "drawing.rs"
Cohesion: 0.08
Nodes (15): ARG_BYTES, atlas(), BATCHES, draw(), Drawing, ForceDirect, install(), prepare_sprites() (+7 more)

### Community 15 - "world/generation.rs"
Cohesion: 0.16
Nodes (13): classify(), generate_with_neighbors(), Ground, populate(), OCTAVES, Row, Terrain, DeepWater (+5 more)

### Community 16 - "update"
Cohesion: 0.20
Nodes (4): Proxy, Region, Shore, update()

### Community 17 - "atlas.rs"
Cohesion: 0.09
Nodes (13): build_tileset(), ChunkRenderer, composite(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel(), Atlas, layers() (+5 more)

### Community 18 - "Plant"
Cohesion: 0.21
Nodes (10): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce (+2 more)

### Community 19 - "SpriteView"
Cohesion: 0.40
Nodes (5): SpriteView, Albedo, Height, Lit, Normals

### Community 20 - "prelude"
Cohesion: 0.16
Nodes (6): CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, RADIUS, WorldConfig

### Community 21 - "local.rs"
Cohesion: 0.15
Nodes (7): BLOCKERS, install(), LIMIT, LocalLight, startup_does_not_spawn_demo_lights(), STRIDE, TEXELS

### Community 22 - "validate.py"
Cohesion: 0.08
Nodes (24): benchmark_pair(), count_tokens(), main(), print_table(), count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings() (+16 more)

### Community 23 - "Clouds"
Cohesion: 0.22
Nodes (6): Clouds, CloudView, Composite, Density, SolarTransmission, wind_edits_and_pause_preserve_cloud_displacement()

### Community 24 - "particles.rs"
Cohesion: 0.12
Nodes (6): ARGS_BYTES, COUNT, draw_spike(), HDR, ParticleView, POSITION_BYTES

### Community 25 - "src/lighting.rs"
Cohesion: 0.12
Nodes (7): create_light_map(), GI_MAPPING, LIGHT_TEXELS, LightMap, LOCAL_HEADER, TerrainMaterial, virtual_time_updates_the_shared_sky_through_midnight_and_pause()

### Community 26 - "Options"
Cohesion: 0.18
Nodes (6): Mode, Environment, Hardware, Off, Options, Params

### Community 27 - "presentation.rs"
Cohesion: 0.07
Nodes (13): panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget (+5 more)

### Community 28 - "gather"
Cohesion: 0.21
Nodes (3): bloom(), gather(), Settings

### Community 29 - "generate"
Cohesion: 0.23
Nodes (14): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), tile_data(), generate(), changing_noise_parameters_resamples_a_normalized_field(), changing_seed_changes_elevation_but_reclassifying_preserves_it(), chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps() (+6 more)

### Community 31 - "transitions.rs"
Cohesion: 0.17
Nodes (12): packed_slopes_use_neighbor_elevations_across_zero(), all_blob_masks_match_the_original_rock_quadrants(), blob(), material(), NEIGHBORS, quadrant(), rock_layer(), sand_border() (+4 more)

### Community 32 - "simulation.rs"
Cohesion: 0.12
Nodes (11): dispatch(), GpuSimulation, HZ, Input, MAX_STEPS, NANOS_PER_SECOND, Particle, Spawn (+3 more)

### Community 34 - "Stream"
Cohesion: 0.16
Nodes (4): prepare(), PreparedChunk, Stream, stream_chunks()

### Community 35 - "streaming/tests.rs"
Cohesion: 0.33
Nodes (6): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 36 - "wind.rs"
Cohesion: 0.21
Nodes (6): EffectWind, FIELD_USAGE, FORMAT, SIZE, Wind, WindSettings

### Community 37 - "memory.rs"
Cohesion: 0.19
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 39 - "WaterSettings"
Cohesion: 0.08
Nodes (15): controls(), panel(), reflection_controls(), controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, sync_surface(), WaterSettings (+7 more)

### Community 40 - "rendering_benchmarks.rs"
Cohesion: 0.05
Nodes (28): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), compare_cascades_to_reference(), diffuse_source(), domain_respects_support_margin_alignment_and_cap() (+20 more)

### Community 41 - "Frame"
Cohesion: 0.18
Nodes (3): configure(), extract(), Frame

### Community 42 - "gi.rs"
Cohesion: 0.13
Nodes (8): configure(), domain_size(), Frame, install(), prepare(), Settings, Targets, TerrainCamera

### Community 43 - "Sites"
Cohesion: 0.31
Nodes (4): identity(), Sites, signed_pages_stagger_requests_and_retire_without_warmup_bursts(), sites_are_stable_bounded_and_classified_at_signed_coordinates()

### Community 44 - "reflection.rs"
Cohesion: 0.22
Nodes (4): CELL_SIZE, SceneInputs, SPAN, WORDS

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 48 - "install"
Cohesion: 0.33
Nodes (5): install(), Mode, Simulation, Spike, UseField

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.07
Nodes (15): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+7 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 53 - "shadows.rs"
Cohesion: 0.08
Nodes (19): CelestialLight, field_tracks_motion_edges_and_capacity_without_using_render_depth(), ASSETS, AssetsData, COUNT, Definition, estimate(), masks_keep_cutouts_and_share_only_matching_tree_geometry() (+11 more)

### Community 56 - "BlockerKind"
Cohesion: 0.40
Nodes (3): BlockerKind, Rock, Vegetation

### Community 64 - "debug.rs"
Cohesion: 0.11
Nodes (6): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, DebugPlugin, draw_chunk_boundaries(), FRAME_HISTORY

### Community 70 - "cli.py"
Cohesion: 0.19
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 73 - "detect.py"
Cohesion: 0.17
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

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

### Community 129 - "src/rendering.rs"
Cohesion: 0.12
Nodes (15): EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK, ROCK_CORNER, ROCK_HEIGHT (+7 more)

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
- **42 isolated node(s):** `Spike`, `Off`, `Environment`, `Hardware`, `Tree` (+37 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 557 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **14 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `gi.rs` to `particle_baseline.rs`, `emit`, `update`, `local.rs`, `particles.rs`, `presentation.rs`, `gather`, `simulation.rs`, `Stream`, `reflection.rs`, `mark_view`, `move_camera`, `panel`, `src/rendering.rs`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Spike`, `Off`, `Environment` to the rest of the system?**
  _42 weakly-connected nodes found - possible missing edges._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08669354838709678 - nodes in this community are weakly interconnected._
- **Why does `WaterSettings` connect `WaterSettings` to `particle_baseline.rs`, `rendering/water.rs`, `atlas.rs`, `local.rs`, `Options`, `gather`, `reflection.rs`, `src/rendering.rs`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 17 INFERRED edges - model-reasoned connections that need verification._
- **Should `emission.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.10098522167487685 - nodes in this community are weakly interconnected._