# Graph Report - minicraft-rust-edition  (2026-12-24)

## Corpus Check
- 111 files · ~128,200 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .wgsl 11, .wesl 6, (none) 4)

## Summary
- 1346 nodes · 2584 edges · 73 communities (62 shown, 11 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 92 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2a271f3f`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- drawing.rs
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
- ChunkRenderer
- world.rs
- Terrain
- setup
- world/generation.rs
- reflection.rs
- WaterSettings
- Plant
- Bindings
- sync_surface
- local.rs
- validate.py
- Clouds
- particles.rs
- presentation.rs
- gather
- generate
- LightingPlugin
- simulation.rs
- Stream
- move_camera
- memory.rs
- panel
- rendering_benchmarks.rs
- gi.rs
- prelude
- compress.py
- console.rs
- panel
- GenerationError
- reflection/gpu.rs
- steps
- wind.rs
- shadows.rs
- mod.rs
- Table
- options
- WaterView
- world_scene
- debug.rs
- src/rendering.rs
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
- atlas.rs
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
- `field_tracks_motion_edges_and_capacity_without_using_render_depth()` --calls--> `source()`  [INFERRED]
  src/lighting/local.rs → src/rendering/reflection/shadows.rs

## Import Cycles
- 2-file cycle: `src/lighting.rs -> src/lighting/clouds.rs -> src/lighting.rs`
- 2-file cycle: `src/rendering/reflection/shadows.rs -> src/rendering/reflection/shadows/assets.rs -> src/rendering/reflection/shadows.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/atlas.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/transitions.rs -> src/rendering.rs`
- 2-file cycle: `src/rendering.rs -> src/rendering/water.rs -> src/rendering.rs`
- 2-file cycle: `src/world.rs -> src/world/generation.rs -> src/world.rs`
- 2-file cycle: `src/debug.rs -> src/debug/console.rs -> src/debug.rs`
- 2-file cycle: `src/debug.rs -> src/streaming.rs -> src/debug.rs`
- 3-file cycle: `src/world.rs -> src/world/generation.rs -> src/world/vegetation.rs -> src/world.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/rendering/particles/emission.rs -> src/rendering.rs`
- 3-file cycle: `src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/rendering.rs`
- 4-file cycle: `src/debug.rs -> src/rendering.rs -> src/rendering/particles/simulation.rs -> src/streaming.rs -> src/debug.rs`

## Communities (73 total, 11 thin omitted)

### Community 0 - "drawing.rs"
Cohesion: 0.11
Nodes (8): ARG_BYTES, BATCHES, draw(), DrawAssets, extract_relief(), QUAD_VERTICES, ReliefAtlas, ShadowImage

### Community 1 - "preview.rs"
Cohesion: 0.21
Nodes (7): Inspector, draw(), position(), Preview, preview_tracks_only_visible_chunks_and_flips_world_y(), WIDTH, SIDE

### Community 2 - "particle_baseline.rs"
Cohesion: 0.11
Nodes (10): capture(), CHUNKS, percentiles(), Sample, SAMPLE, Scene, Site, stage() (+2 more)

### Community 3 - "debug/lighting.rs"
Cohesion: 0.17
Nodes (12): cloud_controls(), controls(), LiveSettings, panel(), particle_wind_controls(), shadow_controls(), Lighting, SpriteView (+4 more)

### Community 4 - "emission.rs"
Cohesion: 0.10
Nodes (16): CELLS, GUARD, HYSTERESIS, identity(), mix(), PAGE, Pages, ParticleEmission (+8 more)

### Community 5 - "rendering/water.rs"
Cohesion: 0.21
Nodes (9): depth_is_clamped_and_independent_of_the_mask(), DEPTH_RANGE, dry_chunks_need_no_image(), FloorMaterial, mask_matches_packed_visibility_and_water_fields_match_across_zero(), pixel(), sample(), water_image() (+1 more)

### Community 6 - "Capacity"
Cohesion: 0.12
Nodes (8): Capacity, .DEFAULT, install(), emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed(), gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples(), gpu_spawns_moves_pauses_expires_and_reuses_slots(), gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping(), load_surface()

### Community 7 - "generation_memory.rs"
Cohesion: 0.19
Nodes (6): generation(), main(), measure(), REGION_CHUNKS, region_coordinates(), REGION_SIDE

### Community 8 - "emit"
Cohesion: 0.09
Nodes (9): daylight(), Clock, create_ripple_map(), emit(), extract(), Frame, prepare(), RippleMap (+1 more)

### Community 9 - "src/lighting.rs"
Cohesion: 0.10
Nodes (10): create_light_map(), extract_sky(), GI_MAPPING, LIGHT_TEXELS, LightMap, LOCAL_HEADER, ShadowMapping, smoothstep() (+2 more)

### Community 10 - "WorldClock"
Cohesion: 0.19
Nodes (9): diffuse_terms_switch_independently_and_preserve_noon(), invalid_clock_edits_and_delta_do_not_advance_time(), light_curves_are_finite_and_continuous_with_normalized_directions(), light_data(), Sky, update_sky(), virtual_time_updates_the_shared_sky_through_midnight_and_pause(), WorldClock (+1 more)

### Community 11 - "ChunkRenderer"
Cohesion: 0.21
Nodes (3): ChunkRenderer, load_tileset(), Tileset

### Community 12 - "world.rs"
Cohesion: 0.29
Nodes (6): CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, STRIDE, VEGETATION_DENSITY, WARP_STRENGTH

### Community 13 - "Terrain"
Cohesion: 0.35
Nodes (10): bounded_transform_matches_dry_squares_including_the_outer_halo(), fill(), HALO, index(), neighbor_bits_preserve_channels_diagonals_and_concave_banks(), RADIUS, squared(), transform() (+2 more)

### Community 14 - "setup"
Cohesion: 0.16
Nodes (10): atlas(), Drawing, light_texture(), prepare_sprites(), setup(), shader(), storage(), gpu_compacts_finalizes_and_resets_per_view() (+2 more)

### Community 15 - "world/generation.rs"
Cohesion: 0.18
Nodes (9): Chunk, .BYTES_PER_CELL, classify(), generate_with_neighbors(), Ground, populate(), OCTAVES, Row (+1 more)

### Community 16 - "reflection.rs"
Cohesion: 0.06
Nodes (21): BlockerKind, Rock, Vegetation, CELL_SIZE, configure(), extract(), Frame, Mode (+13 more)

### Community 17 - "WaterSettings"
Cohesion: 0.15
Nodes (4): toggle(), controls(), panel(), reflection_controls()

### Community 18 - "Plant"
Cohesion: 0.12
Nodes (17): Plant, Birch, Cactus, Daisy, Fern, Oak, Poppy, Spruce (+9 more)

### Community 20 - "sync_surface"
Cohesion: 0.17
Nodes (6): controls_update_existing_materials_without_changing_textures(), pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running(), Surface, sync_surface(), WaterSettings, waves_have_distinct_scales_and_join_at_the_global_time_wrap()

### Community 21 - "local.rs"
Cohesion: 0.15
Nodes (8): BLOCKERS, field_tracks_motion_edges_and_capacity_without_using_render_depth(), install(), LIMIT, LocalLight, startup_does_not_spawn_demo_lights(), STRIDE, TEXELS

### Community 22 - "validate.py"
Cohesion: 0.08
Nodes (24): benchmark_pair(), count_tokens(), main(), print_table(), count_bullets(), extract_code_blocks(), extract_fenced_spans(), extract_headings() (+16 more)

### Community 23 - "Clouds"
Cohesion: 0.22
Nodes (6): Clouds, CloudView, Composite, Density, SolarTransmission, wind_edits_and_pause_preserve_cloud_displacement()

### Community 24 - "particles.rs"
Cohesion: 0.14
Nodes (4): HDR, mark_view(), ParticleView, setup()

### Community 27 - "presentation.rs"
Cohesion: 0.07
Nodes (13): panel(), Canvas, fit(), fit_canvas(), fit_floor(), FLOOR_LAYER, FLOOR_PADDING, FloorTarget (+5 more)

### Community 28 - "gather"
Cohesion: 0.21
Nodes (3): bloom(), gather(), Settings

### Community 29 - "generate"
Cohesion: 0.33
Nodes (10): generate(), changing_noise_parameters_resamples_a_normalized_field(), changing_seed_changes_elevation_but_reclassifying_preserves_it(), chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps(), generation_is_independent_of_order(), padding_matches_neighbors_across_both_axes_at_zero(), plants_respect_terrain_and_spacing_including_chunk_edges(), rejects_input_outside_supported_ranges() (+2 more)

### Community 32 - "simulation.rs"
Cohesion: 0.08
Nodes (15): dispatch(), GpuSimulation, HZ, IMPACT_CAPACITY, Input, MAX_STEPS, NANOS_PER_SECOND, Particle (+7 more)

### Community 34 - "Stream"
Cohesion: 0.16
Nodes (4): prepare(), PreparedChunk, Stream, stream_chunks()

### Community 37 - "memory.rs"
Cohesion: 0.18
Nodes (3): kib(), MemoryAssets, CHUNK_TILE_TEXTURE

### Community 40 - "rendering_benchmarks.rs"
Cohesion: 0.07
Nodes (16): compare_cascades_to_reference(), diffuse_source(), integrate(), reference_blocks_direct_light_and_reflects_color(), reference_scene(), exposed_rock_edges_use_neighbors_across_chunk_boundaries(), offscreen_tree_moves_and_disappears(), read_patch() (+8 more)

### Community 42 - "gi.rs"
Cohesion: 0.12
Nodes (7): configure(), domain_size(), Frame, prepare(), Settings, Targets, domain_respects_support_margin_alignment_and_cap()

### Community 44 - "prelude"
Cohesion: 0.14
Nodes (8): main(), install(), CHUNK_SIZE, CAMERA_LIMIT, CAPACITY, MAX_PENDING, RADIUS, WorldConfig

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
Cohesion: 0.07
Nodes (14): dispatch(), PreparedScene, Tracer, vertices(), Kind, Bank, Birch, Cactus (+6 more)

### Community 51 - "steps"
Cohesion: 0.08
Nodes (24): cargo_features, game, mode, jobs, verify, include, name, on (+16 more)

### Community 52 - "wind.rs"
Cohesion: 0.36
Nodes (3): EffectWind, Wind, WindSettings

### Community 53 - "shadows.rs"
Cohesion: 0.09
Nodes (19): CelestialLight, RIPPLE_USAGE, ASSETS, AssetsData, COUNT, Definition, estimate(), masks_keep_cutouts_and_share_only_matching_tree_geometry() (+11 more)

### Community 55 - "mod.rs"
Cohesion: 0.05
Nodes (22): ALLOCATOR, ALLOCATOR, measure(), rendering_heap_baseline(), DOMAINS, snapshot_fixture(), Cascades, dispatch() (+14 more)

### Community 56 - "Table"
Cohesion: 0.20
Nodes (7): Table, .BYTES, .OCCLUDER_BYTES, .OCCLUDER_STRIDE, .STRIDE, .SURFACE_BYTES, .SURFACE_STRIDE

### Community 57 - "options"
Cohesion: 0.25
Nodes (6): ForceDirect, install(), Presentation, install(), options(), particles_are_enabled_by_default_and_can_be_disabled()

### Community 60 - "WaterView"
Cohesion: 0.33
Nodes (6): WaterView, Composite, Depth, Mask, Normals, Shore

### Community 64 - "debug.rs"
Cohesion: 0.11
Nodes (6): CHUNK_HISTORY, ChunkOverlay, ChunkTimings, DebugPlugin, draw_chunk_boundaries(), FRAME_HISTORY

### Community 69 - "src/rendering.rs"
Cohesion: 0.10
Nodes (17): EXTRA_FRAMES, GRASS, GRID, HALF, PLANTS, ROCK, ROCK_CORNER, ROCK_HEIGHT (+9 more)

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

### Community 129 - "atlas.rs"
Cohesion: 0.08
Nodes (24): build_tileset(), composite(), sheet!, oriented_sand_matches_every_authored_border_pixel(), Atlas, layers(), sprite_relief_matches_source_masks_and_world_axes(), plant_layer() (+16 more)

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
- **41 isolated node(s):** `Lit`, `Albedo`, `Normals`, `Height`, `Composite` (+36 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 559 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TerrainCamera` connect `particle_baseline.rs` to `emit`, `reflection.rs`, `local.rs`, `particles.rs`, `presentation.rs`, `gather`, `simulation.rs`, `Stream`, `move_camera`, `gi.rs`, `src/rendering.rs`, `panel`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `Stream` (e.g. with `panel()` and `panel()`) actually correct?**
  _`Stream` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Lit`, `Albedo`, `Normals` to the rest of the system?**
  _41 weakly-connected nodes found - possible missing edges._
- **Should `drawing.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11494252873563218 - nodes in this community are weakly interconnected._
- **Why does `Stream` connect `Stream` to `preview.rs`, `particle_baseline.rs`, `emit`, `world/generation.rs`, `simulation.rs`, `memory.rs`, `rendering_benchmarks.rs`, `prelude`, `panel`, `GenerationError`, `debug.rs`, `panel`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Are the 17 inferred relationships involving `generate()` (e.g. with `generation()` and `main()`) actually correct?**
  _`generate()` has 17 INFERRED edges - model-reasoned connections that need verification._
- **Should `particle_baseline.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.10846560846560846 - nodes in this community are weakly interconnected._