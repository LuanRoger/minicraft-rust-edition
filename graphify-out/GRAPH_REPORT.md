# Graph Report - minicraft-rust-edition  (2026-12-25)

## Corpus Check
- 114 files · ~136,268 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .wgsl 11, .wesl 6, (none) 4)

## Summary
- 1451 nodes · 2838 edges · 88 communities (70 shown, 18 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 103 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `1e624992`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- drawing.rs
- preview.rs
- particle_baseline.rs
- debug/lighting.rs
- Input
- rendering/water.rs
- Capacity
- generation_memory.rs
- simulation.rs
- src/lighting.rs
- WorldClock
- atlas.rs
- world.rs
- Terrain
- console.rs
- world/generation.rs
- reflection.rs
- WaterSettings
- fit_canvas
- dispatch
- FloorTarget
- rendering/tests.rs
- validate.py
- Clouds
- particles.rs
- prepare
- environment.rs
- presentation.rs
- create_ripple_map
- generate
- LightingPlugin
- streaming/tests.rs
- Chunk
- Stream
- WaterSettings
- move_camera
- memory.rs
- update
- rendering_benchmarks.rs
- SpriteView
- gi.rs
- tools.rs
- GpuSimulation
- compress.py
- Sky
- panel
- GenerationError
- reflection/gpu.rs
- gather
- steps
- streaming.rs
- shadows.rs
- panel
- Options
- prelude
- Frame
- WaterView
- e0.sh
- BlockerKind
- benchmark.py
- Field
- TerrainMaterial
- debug.rs
- emission.rs
- install
- src/rendering.rs
- cli.py
- Plant
- detect.py
- _compress_file_locked
- WaterPlugin
- panel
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
1. `Stream` - 33 edges
2. `generate()` - 30 edges
3. `Clouds` - 26 edges
4. `WaterSettings` - 26 edges
5. `TerrainCamera` - 25 edges
6. `Chunk` - 25 edges
7. `update()` - 24 edges
8. `Terrain` - 24 edges
9. `_compress_file_locked()` - 21 edges
10. `stream_chunks()` - 21 edges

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
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/water.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (88 total, 18 thin omitted)

### Community 0 - "drawing.rs"
Cohesion: 0.06
Nodes (21): ARG_BYTES, atlas(), BATCHES, Bindings, draw(), DrawAssets, Drawing, extract_relief() (+13 more)

### Community 1 - "preview.rs"
Cohesion: 0.19
Nodes (7): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH, SIDE

### Community 2 - "particle_baseline.rs"
Cohesion: 0.08
Nodes (12): install(), main(), capture(), CHUNKS, install(), percentiles(), Sample, SAMPLE (+4 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.24
Nodes (7): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), Lighting

### Community 4 - "Input"
Cohesion: 0.25
Nodes (5): Input, Particle, Rain, Spawn, Step

### Community 5 - "rendering/water.rs"
Cohesion: 0.17
Nodes (10): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), water_image() (+2 more)

### Community 6 - "Capacity"
Cohesion: 0.14
Nodes (7): Capacity, .DEFAULT, emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping(), load_surface()

### Community 7 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 8 - "simulation.rs"
Cohesion: 0.16
Nodes (9): dispatch(), HZ, IMPACT_CAPACITY, MAX_STEPS, NANOS_PER_SECOND, RIPPLE_FORMAT, RIPPLE_SIDE, shader() (+1 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.16
Nodes (7): GI_MAPPING, light_data(), LIGHT_TEXELS, LOCAL_HEADER, ShadowMapping, smoothstep(), upload()

### Community 10 - "WorldClock"
Cohesion: 0.27
Nodes (6): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 11 - "atlas.rs"
Cohesion: 0.11
Nodes (13): animated_water_layers_match_all_eight_source_frames(), build_tileset(), ChunkRenderer, composite(), decorative_pixels_reuse_existing_opaque_swatches(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel() (+5 more)

### Community 12 - "world.rs"
Cohesion: 0.21
Nodes (8): CHUNK_LIMIT, NOISE_FREQUENCY, OCTAVES, SEEDS, STRIDE, Surface, VEGETATION_DENSITY, WARP_STRENGTH

### Community 13 - "Terrain"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 15 - "world/generation.rs"
Cohesion: 0.15
Nodes (13): classify(), generate_with_neighbors(), Ground, populate(), Row, Terrain, DeepWater, Grass (+5 more)

### Community 16 - "reflection.rs"
Cohesion: 0.13
Nodes (7): CELL_SIZE, configure(), extract(), install(), SceneInputs, SPAN, WORDS

### Community 17 - "WaterSettings"
Cohesion: 0.16
Nodes (4): toggle(), controls(), panel(), reflection_controls()

### Community 18 - "fit_canvas"
Cohesion: 0.15
Nodes (5): fit_canvas(), fit_floor(), FloorTarget, Screen, setup()

### Community 21 - "rendering/tests.rs"
Cohesion: 0.23
Nodes (10): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), ground_transforms_keep_quadrants_together_and_leave_directional_art_alone(), only_water_border_layers_mark_land_cutouts(), packed_slopes_use_neighbor_elevations_across_zero(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), signed_detail_placements_are_order_independent_and_clear_of_plants() (+2 more)

### Community 22 - "validate.py"
Cohesion: 0.09
Nodes (20): count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings(), extract_indented_code_blocks(), extract_inline_codes(), extract_numbers(), extract_paths() (+12 more)

### Community 23 - "Clouds"
Cohesion: 0.20
Nodes (6): Clouds, CloudView, Composite, Density, SolarTransmission, wind_edits_and_pause_preserve_cloud_displacement()

### Community 24 - "particles.rs"
Cohesion: 0.11
Nodes (6): HDR, mark_view(), options(), particles_start_enabled_with_rain_off(), Settings, setup()

### Community 25 - "prepare"
Cohesion: 0.11
Nodes (7): daylight(), Clock, emit(), extract(), Frame, prepare(), Simulation

### Community 26 - "environment.rs"
Cohesion: 0.15
Nodes (7): Capture, capture(), effects(), report_device(), set_zoom(), stage(), Canvas

### Community 27 - "presentation.rs"
Cohesion: 0.15
Nodes (8): fit(), FLOOR_LAYER, FLOOR_PADDING, grid_layout(), integer_fit_uses_physical_pixels_even_at_fractional_dpi(), signed_view_origins_preserve_pixel_offsets(), SIZE, view_origin()

### Community 29 - "generate"
Cohesion: 0.32
Nodes (12): generate(), changing_noise_parameters_resamples_a_normalized_field(), changing_seed_changes_elevation_but_reclassifying_preserves_it(), chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps(), generation_is_independent_of_order(), padding_matches_neighbors_across_both_axes_at_zero(), plants_respect_terrain_and_spacing_including_chunk_edges(), rejects_input_outside_supported_ranges() (+4 more)

### Community 31 - "streaming/tests.rs"
Cohesion: 0.32
Nodes (7): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration()

### Community 32 - "Chunk"
Cohesion: 0.22
Nodes (11): all_blob_masks_match_the_original_rock_quadrants(), appearance(), blob(), material(), NEIGHBORS, quadrant(), rock_layer(), sand_border() (+3 more)

### Community 34 - "Stream"
Cohesion: 0.15
Nodes (4): prepare(), PreparedChunk, Stream, stream_chunks()

### Community 35 - "WaterSettings"
Cohesion: 0.17
Nodes (6): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, sync_surface(), WaterSettings, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 37 - "memory.rs"
Cohesion: 0.18
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 39 - "update"
Cohesion: 0.18
Nodes (5): Proxy, Region, Scene, Shore, update()

### Community 40 - "rendering_benchmarks.rs"
Cohesion: 0.05
Nodes (27): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), compare_cascades_to_reference(), diffuse_source(), integrate() (+19 more)

### Community 41 - "SpriteView"
Cohesion: 0.40
Nodes (5): SpriteView, Albedo, Height, Lit, Normals

### Community 42 - "gi.rs"
Cohesion: 0.10
Nodes (8): configure(), domain_size(), Frame, install(), prepare(), Settings, Targets, domain_respects_support_margin_alignment_and_cap()

### Community 43 - "tools.rs"
Cohesion: 0.08
Nodes (13): Controls, Counter, Measured, Overlay, overlay(), panel(), Readback, Sample (+5 more)

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "Sky"
Cohesion: 0.24
Nodes (4): CelestialLight, extract_sky(), Sky, update_sky()

### Community 48 - "GenerationError"
Cohesion: 0.32
Nodes (5): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, Settings

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.07
Nodes (14): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+6 more)

### Community 50 - "gather"
Cohesion: 0.10
Nodes (11): BLOCKERS, bloom(), gather(), install(), LIMIT, LocalLight, Settings, startup_does_not_spawn_demo_lights() (+3 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "streaming.rs"
Cohesion: 0.15
Nodes (6): CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, RADIUS, WorldConfig

### Community 53 - "shadows.rs"
Cohesion: 0.07
Nodes (22): field_tracks_motion_edges_and_capacity_without_using_render_depth(), RIPPLE_USAGE, ASSETS, AssetsData, COUNT, Definition, NAMES, PAD (+14 more)

### Community 55 - "Options"
Cohesion: 0.25
Nodes (5): Mode, Environment, Hardware, Off, Options

### Community 58 - "WaterView"
Cohesion: 0.33
Nodes (6): WaterView, Composite, Depth, Mask, Normals, Shore

### Community 60 - "BlockerKind"
Cohesion: 0.29
Nodes (3): BlockerKind, Rock, Vegetation

### Community 61 - "benchmark.py"
Cohesion: 0.33
Nodes (4): benchmark_pair(), count_tokens(), main(), print_table()

### Community 63 - "TerrainMaterial"
Cohesion: 0.22
Nodes (3): create_light_map(), LightMap, TerrainMaterial

### Community 64 - "debug.rs"
Cohesion: 0.10
Nodes (6): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, DebugPlugin, draw_chunk_boundaries(), FRAME_HISTORY

### Community 65 - "emission.rs"
Cohesion: 0.07
Nodes (24): CELLS, GUARD, HYSTERESIS, identity(), mix(), PAGE, Pages, ParticleEmission (+16 more)

### Community 68 - "install"
Cohesion: 0.25
Nodes (4): install(), install(), install(), install()

### Community 69 - "src/rendering.rs"
Cohesion: 0.11
Nodes (16): DETAILS, EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK, ROCK_CORNER (+8 more)

### Community 70 - "cli.py"
Cohesion: 0.20
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 72 - "Plant"
Cohesion: 0.25
Nodes (8): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce

### Community 73 - "detect.py"
Cohesion: 0.18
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
- **41 isolated node(s):** `Off`, `Environment`, `Hardware`, `Tree`, `Birch` (+36 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 593 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `gather` to `particle_baseline.rs`, `simulation.rs`, `reflection.rs`, `fit_canvas`, `particles.rs`, `prepare`, `environment.rs`, `presentation.rs`, `Stream`, `move_camera`, `update`, `gi.rs`, `tools.rs`, `src/rendering.rs`, `panel`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Off`, `Environment`, `Hardware` to the rest of the system?**
  _41 weakly-connected nodes found - possible missing edges._
- **Should `drawing.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058823529411764705 - nodes in this community are weakly interconnected._
- **Why does `WaterSettings` connect `WaterSettings` to `particle_baseline.rs`, `rendering/water.rs`, `simulation.rs`, `atlas.rs`, `reflection.rs`, `WaterSettings`, `prepare`, `environment.rs`, `tools.rs`, `gather`, `Options`, `WaterView`, `src/rendering.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Are the 20 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 20 INFERRED edges - model-reasoned connections that need verification._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08021390374331551 - nodes in this community are weakly interconnected._