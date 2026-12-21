use super::*;

#[test]
fn chunk_storage_keeps_one_margin_and_no_per_tile_alignment_gaps() {
    let chunk = generate(&Settings::default(), 0, 0);
    let fields = size_of::<f32>() + size_of::<Terrain>() + size_of::<Option<Plant>>();
    assert_eq!(Chunk::BYTES_PER_CELL, fields);
    assert_eq!(
        chunk.allocated_tile_bytes(),
        (SIDE as usize + 2).pow(2) * fields
    );
}

#[test]
fn plants_respect_terrain_and_spacing_including_chunk_edges() {
    let tall = |tile: Tile| {
        matches!(
            tile.plant,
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
        let chunk = generate(&settings, -1, -1);
        let east = generate(&settings, 0, -1);
        let mut count = 0;
        for y in 0..SIDE {
            assert_eq!(chunk.tile(SIDE, y), east.tile(0, y));
            for x in 0..SIDE {
                let tile = chunk.tile(x, y);
                if !tall(tile) {
                    continue;
                }
                count += 1;
                assert_eq!(tile.plant == Some(Plant::Cactus), ground == Terrain::Sand);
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
    let plants = generate(&settings, 0, 0);
    let bare = generate(
        &Settings {
            vegetation: 0.0,
            ..settings
        },
        0,
        0,
    );
    assert_ne!(plants, bare);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let tile = plants.tile(x, y);
            let original = bare.tile(x, y);
            assert_eq!(original.plant, None);
            assert_eq!(tile.elevation, original.elevation);
            assert_eq!(tile.terrain, original.terrain);
            if tile.plant.is_some() {
                assert!(matches!(tile.terrain, Terrain::Grass | Terrain::Sand));
                for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    assert_eq!(plants.tile(x + dx, y + dy).terrain, tile.terrain);
                }
            }
        }
    }
}

#[test]
fn padding_matches_neighbors_across_both_axes_at_zero() {
    let settings = Settings::default();
    let sw = generate(&settings, -1, -1);
    let east = generate(&settings, 0, -1);
    let north = generate(&settings, -1, 0);
    let northeast = generate(&settings, 0, 0);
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
    let a = generate(&settings, -1, 0);
    let b = generate(&settings, 0, -1);
    assert_ne!(a, b);
    assert_eq!(b, generate(&settings, 0, -1));
    assert_eq!(a, generate(&settings, -1, 0));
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
    let original = generate(&settings, 0, 0);
    settings.thresholds = [0.0; 4];
    let rock = generate(&settings, 0, 0);
    for (a, b) in original.rows.iter().zip(&rock.rows) {
        assert_eq!(a.elevation, b.elevation);
        assert_eq!(b.terrain, [Terrain::Rock; STRIDE]);
    }
    settings.seed += 1;
    assert_ne!(rock, generate(&settings, 0, 0));
}

#[test]
fn changing_noise_parameters_resamples_a_normalized_field() {
    let settings = Settings {
        seed: -73,
        ..Default::default()
    };
    let original = generate(&settings, -3, 2);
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
        let chunk = generate(&changed, -3, 2);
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
