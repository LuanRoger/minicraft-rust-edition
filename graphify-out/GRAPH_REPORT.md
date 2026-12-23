# Graph Report - minicraft-rust-edition  (2026-12-23)

## Corpus Check
- 97 files · ~117,944 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 16 file(s) not represented in the graph (top: .wesl 6, .wgsl 5, (none) 4)

## Summary
- 1024 nodes · 1911 edges · 61 communities (50 shown, 11 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 65 edges (avg confidence: 0.68)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f35d9d7d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- WorldClock
- world/generation.rs
- terrain/lighting.rs
- prepare
- prelude
- local.rs
- WaterView
- generate
- WaterSettings
- src/lighting.rs
- move_camera
- rendering/water.rs
- TerrainMaterial
- Terrain
- shore.rs
- world.rs
- reflection.rs
- atlas.rs
- .build
- WaterMaterial
- DebugPlugin
- gather
- validate.py
- sync_surface
- presentation.rs
- generation_memory.rs
- Stream
- memory.rs
- gi.rs
- compress.py
- console.rs
- reflection/gpu.rs
- steps
- shadows.rs
- reflection/tests.rs
- debug.rs
- dispatch
- cli.py
- detect.py
- Chunk
- _compress_file_locked
- GenerationError
- panel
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
3. `update()` - 23 edges
4. `Terrain` - 23 edges
5. `_compress_file_locked()` - 21 edges
6. `Chunk` - 21 edges
7. `panel()` - 20 edges
8. `prepare()` - 19 edges
9. `WaterSettings` - 19 edges
10. `gather()` - 18 edges

## Surprising Connections (you probably didn't know these)
- `generation()` --calls--> `generate()`  [INFERRED]
  benches/generation.rs → src/world/generation.rs
- `main()` --calls--> `generate()`  [INFERRED]
  benches/generation_memory.rs → src/world/generation.rs
- `Stream` --references--> `ChunkTimings`  [INFERRED]
  src/streaming.rs → src/debug.rs
- `LiveSettings` --references--> `ChunkOverlay`  [INFERRED]
  src/debug/terrain.rs → src/debug.rs
- `MemoryAssets` --references--> `TerrainMaterial`  [INFERRED]
  src/debug/memory.rs → src/lighting.rs

## Import Cycles
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`

## Communities (61 total, 11 thin omitted)

### Community 0 - "WorldClock"
Cohesion: 0.20
Nodes (8): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), smoothstep(), update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock, wrap_day()

### Community 1 - "world/generation.rs"
Cohesion: 0.21
Nodes (7): classify(), generate_with_neighbors(), Ground, populate(), OCTAVES, SIDE, thresholds_are_lower_inclusive()

### Community 2 - "terrain/lighting.rs"
Cohesion: 0.21
Nodes (9): cloud_controls(), controls(), shadow_controls(), Lighting, SpriteView, Albedo, Height, Lit (+1 more)

### Community 3 - "prepare"
Cohesion: 0.19
Nodes (3): prepare(), world_scene(), Field

### Community 4 - "prelude"
Cohesion: 0.19
Nodes (6): Clouds, CloudView, Composite, Density, SolarTransmission, wind_edits_and_pause_preserve_cloud_displacement()

### Community 5 - "local.rs"
Cohesion: 0.17
Nodes (6): BLOCKERS, LIMIT, LocalLight, reference(), STRIDE, TEXELS

### Community 6 - "WaterView"
Cohesion: 0.23
Nodes (8): controls(), reflection_controls(), WaterView, Composite, Depth, Mask, Normals, Shore

### Community 7 - "generate"
Cohesion: 0.29
Nodes (11): packed_slopes_use_neighbor_elevations_across_zero(), generate(), changing_noise_parameters_resamples_a_normalized_field(), changing_seed_changes_elevation_but_reclassifying_preserves_it(), chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps(), generation_is_independent_of_order(), padding_matches_neighbors_across_both_axes_at_zero(), plants_respect_terrain_and_spacing_including_chunk_edges() (+3 more)

### Community 8 - "WaterSettings"
Cohesion: 0.24
Nodes (5): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, WaterSettings, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 9 - "src/lighting.rs"
Cohesion: 0.18
Nodes (7): CelestialLight, extract_sky(), light_data(), LIGHT_TEXELS, ShadowMapping, Sky, upload()

### Community 11 - "rendering/water.rs"
Cohesion: 0.17
Nodes (9): offscreen_shadow_occludes_land_only_toward_the_light(), TILE_SIZE, depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample() (+1 more)

### Community 12 - "TerrainMaterial"
Cohesion: 0.22
Nodes (3): create_light_map(), LightMap, TerrainMaterial

### Community 13 - "Terrain"
Cohesion: 0.12
Nodes (17): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce (+9 more)

### Community 14 - "shore.rs"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 15 - "world.rs"
Cohesion: 0.29
Nodes (6): CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, STRIDE, VEGETATION_DENSITY, WARP_STRENGTH

### Community 16 - "reflection.rs"
Cohesion: 0.05
Nodes (19): CELL_SIZE, configure(), extract(), Frame, install(), Mode, Environment, Hardware (+11 more)

### Community 17 - "atlas.rs"
Cohesion: 0.08
Nodes (17): build_tileset(), ChunkRenderer, composite(), load_tileset(), sheet!, oriented_sand_matches_every_authored_border_pixel(), Atlas, layers() (+9 more)

### Community 18 - ".build"
Cohesion: 0.25
Nodes (3): install(), LightingPlugin, install()

### Community 21 - "gather"
Cohesion: 0.18
Nodes (5): bloom(), gather(), Reference, Settings, TerrainCamera

### Community 22 - "validate.py"
Cohesion: 0.08
Nodes (24): benchmark_pair(), count_tokens(), main(), print_table(), count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings() (+16 more)

### Community 27 - "presentation.rs"
Cohesion: 0.10
Nodes (12): Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget, grid_layout() (+4 more)

### Community 31 - "generation_memory.rs"
Cohesion: 0.16
Nodes (7): generation(), ALLOCATOR, main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE

### Community 34 - "Stream"
Cohesion: 0.06
Nodes (22): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH, CHUNK_SIZE, CAMERA_LIMIT (+14 more)

### Community 39 - "memory.rs"
Cohesion: 0.16
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 42 - "gi.rs"
Cohesion: 0.15
Nodes (4): configure(), Frame, Settings, Targets

### Community 45 - "compress.py"
Cohesion: 0.12
Nodes (12): AnthropicSdkUnavailable, call_anthropic_sdk(), call_claude(), call_claude_cli(), call_codex_cli(), call_openai_compat(), call_opencode_cli(), configured_model() (+4 more)

### Community 46 - "console.rs"
Cohesion: 0.11
Nodes (10): CAPACITY, Console, console_keeps_recent_structured_events_and_filters_them(), ConsoleLayer, LogBuffer, LogEntry, matches(), MAX_LINE_BYTES (+2 more)

### Community 49 - "reflection/gpu.rs"
Cohesion: 0.07
Nodes (14): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+6 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 53 - "shadows.rs"
Cohesion: 0.09
Nodes (17): field_tracks_motion_edges_and_capacity_without_using_render_depth(), ASSETS, AssetsData, COUNT, Definition, estimate(), masks_keep_cutouts_and_share_only_matching_tree_geometry(), NAMES (+9 more)

### Community 55 - "reflection/tests.rs"
Cohesion: 0.09
Nodes (10): reference_scene(), compare_cascades_to_reference(), diffuse_source(), integrate(), reference_blocks_direct_light_and_reflects_color(), exposed_rock_edges_use_neighbors_across_chunk_boundaries(), offscreen_tree_moves_and_disappears(), read_patch() (+2 more)

### Community 64 - "debug.rs"
Cohesion: 0.12
Nodes (5): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, draw_chunk_boundaries(), FRAME_HISTORY

### Community 70 - "cli.py"
Cohesion: 0.19
Nodes (7): main(), backup_dir_for(), compress_file(), is_sensitive_path(), legacy_backup_dir_for(), lock_path_for(), _state_base_dir()

### Community 73 - "detect.py"
Cohesion: 0.17
Nodes (6): detect_file_type(), _is_code_line(), is_generated(), _is_json_content(), _is_yaml_content(), should_compress()

### Community 75 - "Chunk"
Cohesion: 0.19
Nodes (12): all_blob_masks_match_the_original_rock_quadrants(), blob(), material(), NEIGHBORS, quadrant(), rock_layer(), sand_border(), tile_image() (+4 more)

### Community 77 - "_compress_file_locked"
Cohesion: 0.12
Nodes (9): build_compress_prompt(), build_fix_prompt(), _compress_file_locked(), find_credential(), _is_smaller_than_body(), mask_code_blocks(), read_source(), restore_code_blocks() (+1 more)

### Community 81 - "GenerationError"
Cohesion: 0.28
Nodes (5): GenerationError, ChunkOutOfRange, InvalidSetting, SeedOutOfRange, Settings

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
Cohesion: 0.11
Nodes (17): EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK, ROCK_CORNER, ROCK_HEIGHT (+9 more)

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
- **39 isolated node(s):** `minicraft-rust-edition`, `Lit`, `Albedo`, `Normals`, `Height` (+34 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 428 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `generate()` connect `generate` to `world/generation.rs`, `rendering/water.rs`, `world.rs`, `atlas.rs`, `generation_memory.rs`, `Stream`, `Chunk`, `GenerationError`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 17 INFERRED edges - model-reasoned connections that need verification._
- **What connects `minicraft-rust-edition`, `Lit`, `Albedo` to the rest of the system?**
  _39 weakly-connected nodes found - possible missing edges._
- **Should `Terrain` be split into smaller, more focused modules?**
  _Cohesion score 0.12380952380952381 - nodes in this community are weakly interconnected._
- **Why does `Stream` connect `Stream` to `memory.rs`, `debug.rs`, `Chunk`, `GenerationError`, `panel`, `panel`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **Should `reflection.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05388471177944862 - nodes in this community are weakly interconnected._