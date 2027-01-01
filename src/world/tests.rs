use super::*;

#[test]
fn layered_margins_repeat_and_landings_are_reciprocal() {
    for seed in [42, -317, i32::MIN] {
        let settings = Settings {
            seed,
            ..Default::default()
        };
        for (x, y) in [(-1, -1), (0, 0), (-CHUNK_LIMIT, CHUNK_LIMIT - 1)] {
            let at = |layer, x, y| generate_layer(&settings, layer, x, y).unwrap();
            let mut previous: Option<Chunk> = None;
            for layer in Layer::ALL {
                let (chunk, sample) = at(layer, x, y);
                let east = at(layer, x + 1, y).0;
                let north = at(layer, x, y + 1).0;
                for u in 0..SIDE {
                    for d in -1..=0 {
                        assert_eq!(chunk.tile(SIDE + d, u), east.tile(d, u));
                        assert_eq!(chunk.tile(u, SIDE + d), north.tile(u, d));
                    }
                    for d in 0..4 {
                        assert_eq!(sample((SIDE + d) as i16, u as i16), east.tile(d, u).terrain);
                        assert_eq!(
                            sample(u as i16, (SIDE + d) as i16),
                            north.tile(u, d).terrain
                        );
                    }
                }
                assert_eq!(chunk, at(layer, x, y).0);
                for i in 0..SIDE * SIDE {
                    let tile = chunk.tile(i % SIDE, i / SIDE);
                    assert_eq!(
                        tile.feature == Some(Feature::StairsUp),
                        previous.as_ref().is_some_and(
                            |p| p.tile(i % SIDE, i / SIDE).feature == Some(Feature::StairsDown)
                        )
                    );
                    if let Some(f @ (Feature::StairsDown | Feature::StairsUp)) = tile.feature {
                        assert!(layer.travel(f).is_some());
                        if matches!(layer, Layer::Sky | Layer::Dungeon) {
                            for dy in -6..=6 {
                                for dx in -6..=6 {
                                    let floor = chunk.tile(i % SIDE + dx, i / SIDE + dy);
                                    assert_eq!(floor.terrain, layer.floor());
                                    assert_eq!(floor.feature, (dx == 0 && dy == 0).then_some(f));
                                }
                            }
                        }
                        assert_eq!(
                            chunk.stair(f),
                            Some((x * SIDE + i % SIDE, y * SIDE + i / SIDE))
                        );
                    }
                }
                previous = Some(chunk);
            }
        }
    }
}

#[test]
fn every_flight_has_a_dry_route_across_signed_regions() {
    use std::collections::{HashSet, VecDeque};
    for seed in [42, 0, -9401] {
        for layer in Layer::ALL.into_iter().filter(|l| *l != Layer::Surface) {
            let mut open = HashSet::new();
            let mut flights = Vec::new();
            let mut deposits = 0;
            let mut pools = 0;
            for y in -1..=1 {
                for x in -1..=1 {
                    let chunk = generate_layer(
                        &Settings {
                            seed,
                            ..Default::default()
                        },
                        layer,
                        x,
                        y,
                    )
                    .unwrap()
                    .0;
                    for i in 0..SIDE * SIDE {
                        let p = (x * SIDE + i % SIDE, y * SIDE + i / SIDE);
                        let tile = chunk.tile(i % SIDE, i / SIDE);
                        if tile.terrain != layer.floor() {
                            pools += usize::from(matches!(
                                tile.terrain,
                                Terrain::Lava | Terrain::ShallowWater | Terrain::DeepWater
                            ));
                            continue;
                        }
                        match tile.feature {
                            Some(Feature::StairsUp | Feature::StairsDown) => flights.push(p),
                            Some(_) => {
                                deposits += 1;
                                continue;
                            }
                            None => (),
                        }
                        open.insert(p);
                    }
                }
            }
            assert!(deposits > 30 && (layer == Layer::Sky || pools > 100));
            assert!(flights.len() >= 2);
            let mut queue = VecDeque::from([flights[0]]);
            let total = open.len();
            while let Some((x, y)) = queue.pop_front() {
                for p in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    if open.remove(&p) {
                        queue.push_back(p);
                    }
                }
            }
            assert!(
                flights.iter().all(|p| !open.contains(p)),
                "{seed} {layer:?}"
            );
            assert!(
                open.len() * 100 < total * 5,
                "{layer:?}: {} / {total} disconnected",
                open.len()
            );
        }
    }
}

#[test]
fn surface_fields_agree_on_signed_margins_and_change_with_seed() {
    let settings = Settings::default();
    let west = generate(&settings, -1, -1).unwrap();
    let east = generate(&settings, 0, -1).unwrap();
    let north = generate(&settings, -1, 0).unwrap();
    for i in -1..=SIDE {
        for j in [-1, 0] {
            assert_eq!(west.surface(SIDE + j, i), east.surface(j, i));
            assert_eq!(west.surface(i, SIDE + j), north.surface(i, j));
        }
    }
    let changed = generate(
        &Settings {
            seed: 123,
            ..settings
        },
        -1,
        -1,
    )
    .unwrap();
    assert_ne!(west.surface(10, 10), changed.surface(10, 10));
}

#[test]
fn chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps() {
    let chunk = generate(&Settings::default(), 0, 0).unwrap();
    assert_eq!(size_of::<Option<Feature>>(), 2);
    let fields = size_of::<f32>()
        + size_of::<Terrain>()
        + size_of::<Option<Feature>>()
        + size_of::<Surface>();
    assert_eq!(Chunk::BYTES_PER_CELL, fields);
    assert_eq!(
        chunk.allocated_tile_bytes(),
        STRIDE * (STRIDE * fields).next_multiple_of(align_of::<Row>())
    );
}

#[test]
fn plants_respect_terrain_and_spacing_including_chunk_edges() {
    let tall = |tile: Tile| {
        matches!(
            tile.plant(),
            Some(Plant::Oak | Plant::Birch | Plant::Spruce | Plant::Cactus)
        )
    };
    for (limits, ground) in [
        ([0.0, 0.0, 0.0, 1.0], Terrain::Grass),
        ([0.0, 0.0, 1.0, 1.0], Terrain::Sand),
    ] {
        let settings = Settings {
            thresholds: limits,
            ..Default::default()
        };
        let chunk = generate(&settings, -1, -1).unwrap();
        let east = generate(&settings, 0, -1).unwrap();
        let mut count = 0;
        for y in 0..SIDE {
            assert_eq!(chunk.tile(SIDE, y), east.tile(0, y));
            for x in 0..SIDE {
                let tile = chunk.tile(x, y);
                if !tall(tile) {
                    continue;
                }
                count += 1;
                assert_eq!(tile.plant() == Some(Plant::Cactus), ground == Terrain::Sand);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx != 0 || dy != 0 {
                            assert!(!tall(chunk.tile(x + dx, y + dy)));
                        }
                    }
                }
            }
        }
        assert!(count > 0);
    }
}

#[test]
fn vegetation_does_not_change_the_ground_or_cover_edges() {
    let settings = Settings::default();
    let plants = generate(&settings, 0, 0).unwrap();
    let bare = generate(
        &Settings {
            vegetation: 0.0,
            ..settings
        },
        0,
        0,
    )
    .unwrap();
    assert_ne!(plants, bare);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let tile = plants.tile(x, y);
            let original = bare.tile(x, y);
            assert_eq!(original.plant(), None);
            assert_eq!(tile.elevation, original.elevation);
            assert_eq!(tile.terrain, original.terrain);
            if tile.plant().is_some() {
                assert!(matches!(tile.terrain, Terrain::Grass | Terrain::Sand));
                assert_eq!(original.feature, None);
                for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    assert_eq!(plants.tile(x + dx, y + dy).terrain, tile.terrain);
                }
            } else {
                assert_eq!(tile.feature, original.feature);
            }
        }
    }
}

#[test]
fn overworld_has_stairs_and_chest_bearing_villages() {
    let settings = Settings::default();
    let mut stairs = 0;
    let mut chests = 0;
    for cy in -2..=2 {
        for cx in -2..=2 {
            let chunk = generate(&settings, cx, cy).unwrap();
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let tile = chunk.tile(x, y);
                    match tile.feature {
                        Some(Feature::StairsDown) => {
                            stairs += 1;
                            assert!(matches!(tile.terrain, Terrain::Grass | Terrain::Rock));
                            let open = |dx, dy| {
                                let next = chunk.tile(x + dx, y + dy);
                                matches!(next.terrain, Terrain::Grass | Terrain::Sand)
                                    && next.feature.is_none()
                            };
                            assert!(open(-1, 0) || open(1, 0));
                            assert!(open(0, -1) || open(0, 1));
                        }
                        Some(Feature::Chest) => {
                            chests += 1;
                            assert_eq!(tile.terrain, Terrain::Grass);
                            assert_eq!(chunk.tile(x, y + 1).feature, Some(Feature::RuinFloor));
                        }
                        Some(Feature::RuinWall | Feature::RuinFloor) => {
                            assert_eq!(tile.terrain, Terrain::Grass);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    assert!(stairs > 0 && chests > 0);
}

#[test]
fn villages_match_across_signed_chunk_seams() {
    let settings = Settings {
        frequency: 0.,
        vegetation: 0.,
        ..Settings::default()
    };
    let mut seam_has_ruin = false;
    for y in -4..=0 {
        for x in -4..0 {
            let right = generate(&settings, x + 1, y).unwrap();
            let left = generate(&settings, x, y).unwrap();
            let up = generate(&settings, x, y + 1).unwrap();
            for i in -1..=SIDE {
                for offset in [-1, 0] {
                    let horizontal = left.tile(SIDE + offset, i);
                    let vertical = left.tile(i, SIDE + offset);
                    assert_eq!(horizontal, right.tile(offset, i));
                    assert_eq!(vertical, up.tile(i, offset));
                    seam_has_ruin |= [horizontal, vertical].iter().any(|tile| {
                        matches!(tile.feature, Some(Feature::RuinFloor | Feature::RuinWall))
                    });
                }
            }
        }
    }
    assert!(seam_has_ruin);
}

#[test]
fn tree_groves_leave_meadows_between_them() {
    let settings = Settings {
        frequency: 0.,
        ..Settings::default()
    };
    let chunk = generate(&settings, -1, -1).unwrap();
    let mut counts = [0; 64];
    for y in 0..SIDE {
        for x in 0..SIDE {
            if matches!(
                chunk.tile(x, y).plant(),
                Some(Plant::Oak | Plant::Birch | Plant::Spruce)
            ) {
                counts[(y / 8 * 8 + x / 8) as usize] += 1;
            }
        }
    }
    assert!(
        counts.contains(&0) && counts.into_iter().max().unwrap() >= 6,
        "{counts:?}"
    );
}

#[test]
fn padding_matches_neighbors_across_both_axes_at_zero() {
    let settings = Settings::default();
    let sw = generate(&settings, -1, -1).unwrap();
    let east = generate(&settings, 0, -1).unwrap();
    let north = generate(&settings, -1, 0).unwrap();
    let northeast = generate(&settings, 0, 0).unwrap();
    for i in 0..SIDE {
        assert_eq!(sw.tile(SIDE, i), east.tile(0, i));
        assert_eq!(sw.tile(SIDE - 1, i), east.tile(-1, i));
        assert_eq!(sw.tile(i, SIDE), north.tile(i, 0));
        assert_eq!(sw.tile(i, SIDE - 1), north.tile(i, -1));
    }
    assert_eq!(sw.tile(SIDE, SIDE), northeast.tile(0, 0));
    assert_eq!(sw.tile(SIDE - 1, SIDE - 1), northeast.tile(-1, -1));
}

#[test]
fn generation_is_independent_of_order() {
    let settings = Settings::default();
    let a = generate(&settings, -1, 0).unwrap();
    let b = generate(&settings, 0, -1).unwrap();
    assert_ne!(a, b);
    assert_eq!(b, generate(&settings, 0, -1).unwrap());
    assert_eq!(a, generate(&settings, -1, 0).unwrap());
}

#[test]
fn thresholds_are_lower_inclusive() {
    let limits = Settings::default().thresholds;
    assert_eq!(classify(0.28, limits), Terrain::ShallowWater);
    assert_eq!(classify(0.46, limits), Terrain::Grass);
    assert_eq!(classify(0.80, limits), Terrain::Rock);
}

#[test]
fn changing_seed_changes_elevation_but_reclassifying_preserves_it() {
    let mut settings = Settings::default();
    let original = generate(&settings, 0, 0).unwrap();
    settings.thresholds = [0.0; 4];
    let rock = generate(&settings, 0, 0).unwrap();
    for (a, b) in original.rows.iter().zip(&rock.rows) {
        assert_eq!(a.elevation, b.elevation);
        assert_eq!(b.terrain, [Terrain::Rock; STRIDE]);
    }
    settings.seed += 1;
    assert_ne!(rock, generate(&settings, 0, 0).unwrap());
}

#[test]
fn changing_noise_parameters_resamples_a_normalized_field() {
    let settings = Settings {
        seed: -73,
        ..Default::default()
    };
    let original = generate(&settings, -3, 2).unwrap();
    for changed in [
        Settings {
            frequency: 0.045,
            ..settings
        },
        Settings {
            warp_strength: 0.0,
            ..settings
        },
        Settings {
            warp_frequency: 0.035,
            ..settings
        },
    ] {
        let chunk = generate(&changed, -3, 2).unwrap();
        assert!(
            chunk
                .rows
                .iter()
                .flat_map(|row| &row.elevation)
                .all(|elevation| (0.0..=1.0).contains(elevation))
        );
        assert!(
            chunk
                .rows
                .iter()
                .zip(&original.rows)
                .any(|(a, b)| a.elevation != b.elevation)
        );
    }
}

#[test]
fn supported_endpoints_generate_with_maximum_noise_settings() {
    for seed in [*SEEDS.start(), *SEEDS.end()] {
        let settings = Settings {
            seed,
            frequency: *NOISE_FREQUENCY.end(),
            warp_frequency: *NOISE_FREQUENCY.end(),
            warp_strength: *WARP_STRENGTH.end(),
            thresholds: [0.0, 0.0, 0.0, 1.0],
            vegetation: *VEGETATION_DENSITY.end(),
        };
        for edge in [-CHUNK_LIMIT, CHUNK_LIMIT] {
            let chunk = generate(&settings, edge, edge).unwrap();
            let neighbor = generate(&settings, edge - edge.signum(), edge).unwrap();
            let (same_x, neighbor_x) = if edge < 0 { (SIDE, 0) } else { (-1, SIDE - 1) };
            for y in -1..=SIDE {
                assert_eq!(chunk.tile(same_x, y), neighbor.tile(neighbor_x, y));
            }
            assert!(
                chunk
                    .rows
                    .iter()
                    .flat_map(|row| &row.elevation)
                    .all(|e| (0.0..=1.0).contains(e))
            );
            assert!(
                chunk
                    .rows
                    .iter()
                    .flat_map(|row| &row.features)
                    .any(Option::is_some)
            );
        }
    }
}

#[test]
fn rejects_input_outside_supported_ranges() {
    let settings = Settings::default();
    for seed in [*SEEDS.end() + 1, i32::MAX] {
        assert_eq!(
            generate(&Settings { seed, ..settings }, 0, 0),
            Err(GenerationError::SeedOutOfRange(seed))
        );
    }
    for (x, y) in [
        (-CHUNK_LIMIT - 1, 0),
        (0, CHUNK_LIMIT + 1),
        (i32::MIN, i32::MAX),
    ] {
        assert_eq!(
            generate(&settings, x, y),
            Err(GenerationError::ChunkOutOfRange { x, y })
        );
    }
    for invalid in [
        Settings {
            frequency: f32::NAN,
            ..settings
        },
        Settings {
            warp_frequency: 1.0,
            ..settings
        },
        Settings {
            warp_strength: f32::INFINITY,
            ..settings
        },
        Settings {
            vegetation: -1.0,
            ..settings
        },
        Settings {
            thresholds: [0.4, 0.2, 0.5, 0.8],
            ..settings
        },
        Settings {
            thresholds: [0.0, 0.2, 0.5, 1.1],
            ..settings
        },
    ] {
        assert!(matches!(
            generate(&invalid, 0, 0),
            Err(GenerationError::InvalidSetting(_))
        ));
    }
}
