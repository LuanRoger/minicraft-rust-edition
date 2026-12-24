# Graph Report - minicraft-rust-edition  (2026-12-24)

## Corpus Check
- 112 files · ~124,408 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 25 file(s) not represented in the graph (top: .wgsl 14, .wesl 6, (none) 4)

## Summary
- 1429 nodes · 2730 edges · 83 communities (68 shown, 15 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 85 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `33fb2b5e`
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
- lights.rs
- world.rs
- Terrain
- drawing.rs
- world/generation.rs
- update
- WaterSettings
- Plant
- SpriteView
- sync_surface
- local.rs
- validate.py
- Clouds
- particles.rs
- TerrainMaterial
- Params
- presentation.rs
- gather
- generate
- LightingPlugin
- transitions.rs
- simulation.rs
- Stream
- streaming/tests.rs
- move_camera
- memory.rs
- panel
- rendering_benchmarks.rs
- reflection.rs
- gi.rs
- Sites
- streaming.rs
- compress.py
- console.rs
- panel
- GenerationError
- reflection/gpu.rs
- ParticleDraw
- steps
- wind.rs
- Frame
- Input
- dispatch
- Table
- setup
- Mode
- mark_view
- WaterView
- world_scene
- debug.rs
- WaterPlugin
- cli.py
- detect.py
- _compress_file_locked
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
6. `TerrainCamera` - 22 edges
7. `_compress_file_locked()` - 21 edges
8. `GpuSimulation` - 20 edges
9. `WaterSettings` - 20 edges
10. `Clouds` - 20 edges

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
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`
- 4-file cycle: `src/rendering.rs -> src/rendering/particles/lights.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 4-file cycle: `src/rendering.rs -> src/rendering/particles/lights.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 5-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/lights.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (83 total, 15 thin omitted)

### Community 1 - "preview.rs"
Cohesion: 0.23
Nodes (6): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 2 - "particle_baseline.rs"
Cohesion: 0.09
Nodes (11): main(), capture(), CHUNKS, install(), percentiles(), Sample, SAMPLE, Scene (+3 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.17
Nodes (7): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), toggle()

### Community 4 - "emission.rs"
Cohesion: 0.10
Nodes (14): CELLS, daylight(), GUARD, HYSTERESIS, mix(), PAGE, Pages, ParticleEmission (+6 more)

### Community 5 - "rendering/water.rs"
Cohesion: 0.23
Nodes (9): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), water_image() (+1 more)

### Community 6 - "Capacity"
Cohesion: 0.13
Nodes (8): Capacity, .DEFAULT, install(), emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping(), load_surface()

### Community 7 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 8 - "emit"
Cohesion: 0.13
Nodes (5): create_ripple_map(), emit(), extract(), Frame, RippleMap

### Community 9 - "src/lighting.rs"
Cohesion: 0.12
Nodes (10): CelestialLight, extract_sky(), GI_MAPPING, light_data(), LIGHT_TEXELS, LOCAL_HEADER, ShadowMapping, Sky (+2 more)

### Community 10 - "WorldClock"
Cohesion: 0.20
Nodes (7): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 11 - "lights.rs"
Cohesion: 0.09
Nodes (9): Budget, create_map(), extract(), install(), ParticleLightMap, Scene, select(), Selection (+1 more)

### Community 12 - "world.rs"
Cohesion: 0.29
Nodes (6): CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, STRIDE, VEGETATION_DENSITY, WARP_STRENGTH

### Community 13 - "Terrain"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "drawing.rs"
Cohesion: 0.06
Nodes (23): ARG_BYTES, atlas(), BATCHES, Bindings, draw(), DrawAssets, Drawing, extract_relief() (+15 more)

### Community 15 - "world/generation.rs"
Cohesion: 0.23
Nodes (6): classify(), generate_with_neighbors(), Ground, populate(), OCTAVES, thresholds_are_lower_inclusive()

### Community 16 - "update"
Cohesion: 0.13
Nodes (6): Frame, Proxy, Region, Scene, Shore, update()

### Community 17 - "WaterSettings"
Cohesion: 0.13
Nodes (9): controls(), panel(), reflection_controls(), Mode, Environment, Hardware, Off, Options (+1 more)

### Community 18 - "Plant"
Cohesion: 0.12
Nodes (17): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce (+9 more)

### Community 19 - "SpriteView"
Cohesion: 0.22
Nodes (7): Lighting, SpriteView, Albedo, Height, Lit, Normals, SceneInputs

### Community 20 - "sync_surface"
Cohesion: 0.16
Nodes (5): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, sync_surface(), waves_have_distinct_scales_and_join_at_the_global_time_wrap()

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
Nodes (6): ARGS_BYTES, COUNT, dispatch_spike(), draw_spike(), HDR, POSITION_BYTES

### Community 25 - "TerrainMaterial"
Cohesion: 0.22
Nodes (3): create_light_map(), LightMap, TerrainMaterial

### Community 26 - "Params"
Cohesion: 0.18
Nodes (4): BlockerKind, Rock, Vegetation, Params

### Community 27 - "presentation.rs"
Cohesion: 0.07
Nodes (13): panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget (+5 more)

### Community 28 - "gather"
Cohesion: 0.20
Nodes (4): bloom(), gather(), Settings, TerrainCamera

### Community 29 - "generate"
Cohesion: 0.19
Nodes (16): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), only_water_border_layers_mark_land_cutouts(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), tile_data(), generate(), changing_noise_parameters_resamples_a_normalized_field() (+8 more)

### Community 31 - "transitions.rs"
Cohesion: 0.17
Nodes (13): packed_slopes_use_neighbor_elevations_across_zero(), all_blob_masks_match_the_original_rock_quadrants(), blob(), material(), NEIGHBORS, quadrant(), rock_layer(), sand_border() (+5 more)

### Community 32 - "simulation.rs"
Cohesion: 0.09
Nodes (12): dispatch(), GpuSimulation, HZ, IMPACT_CAPACITY, MAX_STEPS, NANOS_PER_SECOND, RIPPLE_FORMAT, RIPPLE_SIDE (+4 more)

### Community 34 - "Stream"
Cohesion: 0.14
Nodes (6): CAMERA_LIMIT, prepare(), PreparedChunk, Stream, stream_chunks(), WorldConfig

### Community 35 - "streaming/tests.rs"
Cohesion: 0.33
Nodes (6): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 37 - "memory.rs"
Cohesion: 0.16
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 40 - "rendering_benchmarks.rs"
Cohesion: 0.05
Nodes (28): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), compare_cascades_to_reference(), diffuse_source(), domain_respects_support_margin_alignment_and_cap() (+20 more)

### Community 41 - "reflection.rs"
Cohesion: 0.14
Nodes (6): CELL_SIZE, configure(), extract(), SPAN, WORDS, SIDE

### Community 42 - "gi.rs"
Cohesion: 0.13
Nodes (7): configure(), domain_size(), Frame, install(), prepare(), Settings, Targets

### Community 43 - "Sites"
Cohesion: 0.26
Nodes (4): identity(), Sites, signed_pages_stagger_requests_and_retire_without_warmup_bursts(), sites_are_stable_bounded_and_classified_at_signed_coordinates()

### Community 44 - "streaming.rs"
Cohesion: 0.20
Nodes (4): CHUNK_SIZE, CAPACITY, MAX_PENDING, RADIUS

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 48 - "GenerationError"
Cohesion: 0.28
Nodes (5): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, Settings

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.06
Nodes (21): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+13 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "wind.rs"
Cohesion: 0.19
Nodes (6): EffectWind, FIELD_USAGE, FORMAT, SIZE, Wind, WindSettings

### Community 53 - "Frame"
Cohesion: 0.18
Nodes (5): field_tracks_motion_edges_and_capacity_without_using_render_depth(), Frame, Params, Shape, source()

### Community 54 - "Input"
Cohesion: 0.12
Nodes (8): Clock, Input, Particle, prepare(), Rain, Simulation, Spawn, Step

### Community 56 - "Table"
Cohesion: 0.20
Nodes (7): Table, .BYTES, .OCCLUDER_BYTES, .OCCLUDER_STRIDE, .STRIDE, .SURFACE_BYTES, .SURFACE_STRIDE

### Community 57 - "setup"
Cohesion: 0.25
Nodes (6): install(), Mode, Simulation, Spike, setup(), UseField

### Community 58 - "Mode"
Cohesion: 0.29
Nodes (6): default_projection_uses_requested_height(), Mode, Off, Projected, Settings, offscreen_shadow_occludes_land_only_toward_the_light()

### Community 60 - "WaterView"
Cohesion: 0.33
Nodes (6): WaterView, Composite, Depth, Mask, Normals, Shore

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
Cohesion: 0.06
Nodes (26): build_tileset(), ChunkRenderer, composite(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel(), Atlas, layers() (+18 more)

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
- **42 isolated node(s):** `Spike`, `Composite`, `Mask`, `Depth`, `Shore` (+37 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 589 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **15 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `gather` to `particle_baseline.rs`, `emit`, `lights.rs`, `update`, `local.rs`, `particles.rs`, `presentation.rs`, `simulation.rs`, `Stream`, `move_camera`, `reflection.rs`, `gi.rs`, `mark_view`, `panel`, `src/rendering.rs`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Spike`, `Composite`, `Mask` to the rest of the system?**
  _42 weakly-connected nodes found - possible missing edges._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09425287356321839 - nodes in this community are weakly interconnected._
- **Why does `Stream` connect `Stream` to `preview.rs`, `particle_baseline.rs`, `transitions.rs`, `simulation.rs`, `streaming/tests.rs`, `memory.rs`, `streaming.rs`, `panel`, `GenerationError`, `Input`, `debug.rs`, `panel`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 17 INFERRED edges - model-reasoned connections that need verification._
- **Should `emission.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.10317460317460317 - nodes in this community are weakly interconnected._