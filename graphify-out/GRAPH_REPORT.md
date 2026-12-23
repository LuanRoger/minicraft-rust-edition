# Graph Report - minicraft-rust-edition  (2026-12-23)

## Corpus Check
- 102 files · ~119,831 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 16 file(s) not represented in the graph (top: .wesl 6, .wgsl 5, (none) 4)

## Summary
- 1081 nodes · 2002 edges · 68 communities (54 shown, 14 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 79 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d1b6d3e7`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- update
- preview.rs
- shadows/gpu.rs
- debug/lighting.rs
- streaming.rs
- rendering/water.rs
- streaming/tests.rs
- generation_memory.rs
- Kind
- src/lighting.rs
- WorldClock
- Options
- world.rs
- Terrain
- BlockerKind
- world/generation.rs
- reflection.rs
- atlas.rs
- Plant
- WaterSettings
- local.rs
- validate.py
- Clouds
- Sky
- TerrainMaterial
- WaterView
- presentation.rs
- SpriteView
- generate
- LightingPlugin
- transitions.rs
- WaterPlugin
- Stream
- Frame
- GenerationError
- panel
- gi.rs
- compress.py
- console.rs
- reflection/gpu.rs
- steps
- shadows.rs
- rendering_benchmarks.rs
- debug.rs
- dispatch
- cli.py
- detect.py
- _compress_file_locked
- panel
- panel
- caveman-explore/tests/skill-file.test.mjs
- file_lock
- panel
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
1. `generate()` - 27 edges
2. `Stream` - 25 edges
3. `Terrain` - 23 edges
4. `update()` - 23 edges
5. `_compress_file_locked()` - 21 edges
6. `Chunk` - 21 edges
7. `prepare()` - 21 edges
8. `WaterSettings` - 18 edges
9. `gather()` - 18 edges
10. `ChunkRenderer` - 17 edges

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
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`

## Communities (68 total, 14 thin omitted)

### Community 0 - "update"
Cohesion: 0.18
Nodes (5): Proxy, Region, Scene, Shore, update()

### Community 1 - "preview.rs"
Cohesion: 0.23
Nodes (6): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH

### Community 3 - "debug/lighting.rs"
Cohesion: 0.23
Nodes (6): cloud_controls(), controls(), LiveSettings, panel(), shadow_controls(), Lighting

### Community 4 - "streaming.rs"
Cohesion: 0.14
Nodes (8): CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, prepare(), PreparedChunk, RADIUS, WorldConfig

### Community 5 - "rendering/water.rs"
Cohesion: 0.20
Nodes (11): TILE_SIZE, depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample() (+3 more)

### Community 6 - "streaming/tests.rs"
Cohesion: 0.21
Nodes (7): assets_settled(), chunk_assets_are_reclaimed_after_travel_and_regeneration(), crossing_zero_unloads_chunks_and_regeneration_rejects_old_results(), streaming_app(), update_until(), water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration(), Settings

### Community 7 - "generation_memory.rs"
Cohesion: 0.15
Nodes (8): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE, ALLOCATOR

### Community 8 - "Kind"
Cohesion: 0.22
Nodes (9): Kind, Bank, Birch, Cactus, Fern, Ridge, Rock, Spruce (+1 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.14
Nodes (7): GI_MAPPING, light_data(), LIGHT_TEXELS, LOCAL_HEADER, ShadowMapping, smoothstep(), upload()

### Community 10 - "WorldClock"
Cohesion: 0.22
Nodes (7): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 11 - "Options"
Cohesion: 0.25
Nodes (5): Mode, Environment, Hardware, Off, Options

### Community 12 - "world.rs"
Cohesion: 0.25
Nodes (7): CHUNK_LIMIT, NOISE_FREQUENCY, OCTAVES, SEEDS, STRIDE, VEGETATION_DENSITY, WARP_STRENGTH

### Community 13 - "Terrain"
Cohesion: 0.30
Nodes (11): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+3 more)

### Community 14 - "BlockerKind"
Cohesion: 0.29
Nodes (3): BlockerKind, Rock, Vegetation

### Community 15 - "world/generation.rs"
Cohesion: 0.18
Nodes (11): classify(), generate_with_neighbors(), Ground, populate(), Row, Terrain, DeepWater, Grass (+3 more)

### Community 16 - "reflection.rs"
Cohesion: 0.13
Nodes (7): CELL_SIZE, configure(), extract(), install(), SceneInputs, SPAN, WORDS

### Community 17 - "atlas.rs"
Cohesion: 0.07
Nodes (14): kib(), MemoryAssets, build_tileset(), ChunkRenderer, composite(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel() (+6 more)

### Community 18 - "Plant"
Cohesion: 0.21
Nodes (10): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce (+2 more)

### Community 20 - "WaterSettings"
Cohesion: 0.17
Nodes (6): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, sync_surface(), WaterSettings, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 21 - "local.rs"
Cohesion: 0.06
Nodes (13): BLOCKERS, bloom(), gather(), install(), LIMIT, LocalLight, Reference, reference() (+5 more)

### Community 22 - "validate.py"
Cohesion: 0.08
Nodes (24): benchmark_pair(), count_tokens(), main(), print_table(), count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings() (+16 more)

### Community 23 - "Clouds"
Cohesion: 0.21
Nodes (6): Clouds, CloudView, Composite, Density, SolarTransmission, wind_edits_and_pause_preserve_cloud_displacement()

### Community 25 - "TerrainMaterial"
Cohesion: 0.13
Nodes (5): create_light_map(), extract_sky(), LightMap, Field, TerrainMaterial

### Community 26 - "WaterView"
Cohesion: 0.33
Nodes (6): WaterView, Composite, Depth, Mask, Normals, Shore

### Community 27 - "presentation.rs"
Cohesion: 0.07
Nodes (13): panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget (+5 more)

### Community 28 - "SpriteView"
Cohesion: 0.40
Nodes (5): SpriteView, Albedo, Height, Lit, Normals

### Community 29 - "generate"
Cohesion: 0.18
Nodes (17): both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline(), only_water_border_layers_mark_land_cutouts(), rock_inside_corners_face_outward_and_join_border_shading(), rock_quadrants_sample_adjacent_chunks_across_zero(), shorelines_use_land_under_water_and_elevation_hides_plants(), tile_data(), generate(), changing_noise_parameters_resamples_a_normalized_field() (+9 more)

### Community 31 - "transitions.rs"
Cohesion: 0.16
Nodes (12): packed_slopes_use_neighbor_elevations_across_zero(), all_blob_masks_match_the_original_rock_quadrants(), blob(), material(), NEIGHBORS, quadrant(), rock_layer(), sand_border() (+4 more)

### Community 36 - "GenerationError"
Cohesion: 0.38
Nodes (4): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange

### Community 39 - "panel"
Cohesion: 0.18
Nodes (3): controls(), panel(), reflection_controls()

### Community 42 - "gi.rs"
Cohesion: 0.07
Nodes (14): configure(), domain_size(), Frame, install(), prepare(), reference_scene(), world_scene(), Settings (+6 more)

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.16
Nodes (4): dispatch(), PreparedScene, Tracer, vertices()

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 53 - "shadows.rs"
Cohesion: 0.09
Nodes (18): field_tracks_motion_edges_and_capacity_without_using_render_depth(), ASSETS, AssetsData, COUNT, Definition, estimate(), masks_keep_cutouts_and_share_only_matching_tree_geometry(), NAMES (+10 more)

### Community 55 - "rendering_benchmarks.rs"
Cohesion: 0.06
Nodes (22): measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), scene_bytes(), chunk_fixture(), rendering_cpu_baseline(), rendering_upload_baseline() (+14 more)

### Community 64 - "debug.rs"
Cohesion: 0.10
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
Nodes (16): EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK, ROCK_CORNER, ROCK_HEIGHT (+8 more)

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
- **41 isolated node(s):** `Environment`, `Hardware`, `Off`, `Rock`, `Vegetation` (+36 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 458 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **14 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `local.rs` to `update`, `reflection.rs`, `presentation.rs`, `Stream`, `gi.rs`, `panel`, `src/rendering.rs`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 17 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Environment`, `Hardware`, `Off` to the rest of the system?**
  _41 weakly-connected nodes found - possible missing edges._
- **Should `streaming.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.13725490196078433 - nodes in this community are weakly interconnected._
- **Why does `Stream` connect `Stream` to `preview.rs`, `streaming.rs`, `streaming/tests.rs`, `atlas.rs`, `transitions.rs`, `GenerationError`, `debug.rs`, `panel`, `panel`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **Should `generation_memory.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.14705882352941177 - nodes in this community are weakly interconnected._