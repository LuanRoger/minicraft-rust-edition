use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "minicraft-save-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> SaveData {
    snapshot(
        &Game::default(),
        &Player::default(),
        &Stream::default(),
        &WorldConfig::default(),
        &WorldClock::default(),
        &Weather::default(),
        &Clouds::default(),
    )
}

#[test]
fn round_trip_and_backup_recovery() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    assert!(load_from_paths(&paths).unwrap().is_none());
    let mut data = fixture();
    data.player.feet = [-128., 256.];
    data.layer = world::Layer::Sky;
    data.game.sky_defeated = true;
    save_to_paths(&paths, &data).unwrap();
    assert!(paths.dir.is_dir());
    let loaded = load_from_paths(&paths).unwrap().unwrap();
    assert_eq!(loaded.data.player.feet, data.player.feet);
    assert_eq!(loaded.data.layer, data.layer);
    assert!(loaded.data.game.sky_defeated);
    data.player.feet = [42., 42.];
    save_to_paths(&paths, &data).unwrap();
    fs::write(&paths.save, b"truncated").unwrap();
    let recovered = load_from_paths(&paths).unwrap().unwrap();
    assert!(recovered.from_backup);
    assert_eq!(recovered.data.player.feet, [-128., 256.]);
}

#[test]
fn invalid_save_does_not_replace_valid_file() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let mut data = fixture();
    save_to_paths(&paths, &data).unwrap();
    let before = fs::read(&paths.save).unwrap();
    data.player.feet[0] = f64::NAN;
    assert!(save_to_paths(&paths, &data).is_err());
    assert_eq!(fs::read(&paths.save).unwrap(), before);
}

#[test]
fn unsupported_and_corrupt_files_are_rejected() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    save_to_paths(&paths, &fixture()).unwrap();
    let bytes = fs::read_to_string(&paths.save).unwrap();
    fs::write(&paths.save, bytes.replacen("schema=1", "schema=999", 1)).unwrap();
    assert!(matches!(
        load_from_paths(&paths),
        Err(SaveError::UnsupportedSchema(999))
    ));
    fs::write(
        &paths.save,
        bytes.replacen("generation=1", "generation=999", 1),
    )
    .unwrap();
    assert!(matches!(
        load_from_paths(&paths),
        Err(SaveError::UnsupportedGeneration(999))
    ));
    fs::write(&paths.save, b"bad").unwrap();
    assert!(load_from_paths(&paths).is_err());
}

#[test]
fn missing_primary_can_recover_backup() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let data = fixture();
    save_to_paths(&paths, &data).unwrap();
    save_to_paths(&paths, &data).unwrap();
    fs::remove_file(&paths.save).unwrap();
    assert!(load_from_paths(&paths).unwrap().unwrap().from_backup);
}

#[test]
fn paths_follow_executable_and_directory_failures_are_reported() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    assert_eq!(paths.dir, dir.0.join("saves"));
    fs::write(&paths.dir, b"not a directory").unwrap();
    assert!(save_to_paths(&paths, &fixture()).is_err());
}

#[test]
fn interrupted_write_preserves_primary_and_backup() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let mut data = fixture();
    save_to_paths(&paths, &data).unwrap();
    data.player.feet = [100., 100.];
    save_to_paths(&paths, &data).unwrap();
    let primary = fs::read(&paths.save).unwrap();
    let backup = fs::read(&paths.backup).unwrap();
    fs::create_dir(&paths.temp).unwrap();
    data.player.feet = [200., 200.];
    assert!(save_to_paths(&paths, &data).is_err());
    assert_eq!(fs::read(&paths.save).unwrap(), primary);
    assert_eq!(fs::read(&paths.backup).unwrap(), backup);
}

#[test]
fn corrupt_primary_never_replaces_valid_backup() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let mut data = fixture();
    save_to_paths(&paths, &data).unwrap();
    data.player.feet = [100., 100.];
    save_to_paths(&paths, &data).unwrap();
    let backup = fs::read(&paths.backup).unwrap();
    fs::write(&paths.save, b"corrupt").unwrap();
    save_to_paths(&paths, &data).unwrap();
    assert_eq!(fs::read(&paths.backup).unwrap(), backup);
}

#[test]
fn copied_save_loads_beside_relocated_executable() {
    let original = TestDir::new();
    let relocated = TestDir::new();
    let source = SavePaths::beside_exe(&original.0.join("game")).unwrap();
    let destination = SavePaths::beside_exe(&relocated.0.join("game")).unwrap();
    save_to_paths(&source, &fixture()).unwrap();
    fs::create_dir(&destination.dir).unwrap();
    fs::copy(&source.save, &destination.save).unwrap();
    assert!(load_from_paths(&destination).unwrap().is_some());
}

#[test]
fn new_world_archives_original_and_backup_without_overwriting() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let mut data = fixture();
    save_to_paths(&paths, &data).unwrap();
    data.player.feet = [100., 100.];
    save_to_paths(&paths, &data).unwrap();
    let primary = fs::read(&paths.save).unwrap();
    let backup = fs::read(&paths.backup).unwrap();
    archive_world(&paths).unwrap();
    archive_world(&paths).unwrap();
    for name in ["archive-000001", "archive-000002"] {
        assert_eq!(
            fs::read(paths.dir.join(name).join(SAVE_FILE)).unwrap(),
            primary
        );
        assert_eq!(
            fs::read(paths.dir.join(name).join(BACKUP_FILE)).unwrap(),
            backup
        );
    }
    assert_eq!(fs::read(&paths.save).unwrap(), primary);
    assert_eq!(fs::read(&paths.backup).unwrap(), backup);
}

#[test]
fn archive_failure_does_not_touch_the_existing_world() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    save_to_paths(&paths, &fixture()).unwrap();
    let primary = fs::read(&paths.save).unwrap();
    fs::create_dir(&paths.backup).unwrap();
    assert!(archive_world(&paths).is_err());
    assert_eq!(fs::read(&paths.save).unwrap(), primary);
}

fn rich_fixture() -> SaveData {
    use gameplay::{Item, creatures::Kind};
    use world::{Feature, Layer, Structure};
    let mut data = fixture();
    data.settings.seed = 123456;
    data.world_id = world_id(&data.settings);
    data.layer = Layer::Iron;
    data.player.feet = [-128., 256.];
    data.game.vitals.health = 9;
    data.game.vitals.stamina = 44.;
    data.game.vitals.hunger = 33.;
    data.game.sky_defeated = true;
    data.game.bag.selected = 3;
    data.game.bag.slots[0] = Some(StackSave {
        item: Item::Wood,
        count: 17,
        uses: 0,
    });
    data.game.bag.slots[3] = Some(StackSave {
        item: Item::IronPick,
        count: 1,
        uses: 7,
    });
    data.game.bag.slots[4] = Some(StackSave {
        item: Item::WoodSword,
        count: 1,
        uses: 7,
    });
    data.game.bag.slots[5] = Some(StackSave {
        item: Item::GoldPick,
        count: 1,
        uses: 31,
    });
    data.game.armor = Some(StackSave {
        item: Item::IronArmor,
        count: 1,
        uses: 11,
    });
    let mut chest = InventorySave {
        slots: vec![None; 36],
        selected: 0,
    };
    chest.slots[2] = data.game.bag.slots[0];
    chest.slots[3] = Some(StackSave {
        item: Item::WoodShovel,
        count: 1,
        uses: 5,
    });
    chest.slots[4] = Some(StackSave {
        item: Item::GoldShovel,
        count: 1,
        uses: 9,
    });
    data.game.chests = vec![
        ChestSave {
            layer: Layer::Surface,
            cell: [4, 5],
            inventory: chest,
        },
        ChestSave {
            layer: Layer::Iron,
            cell: [-4, 5],
            inventory: InventorySave {
                slots: vec![None; 36],
                selected: 0,
            },
        },
    ];
    data.game.farm.now = 200.;
    data.game.farm.rain_until = 220.;
    data.game.farm.wet_seconds = 30.;
    data.game.farm.plots.push(PlotSave {
        cell: [-3, 7],
        crop: Some(Item::Seeds),
        planted: 100.,
        rain_at_planting: 10.,
        watered_until: 210.,
        watered_seconds: 35.,
        irrigated: true,
        fertilized: false,
    });
    data.game.drops.push(DropSave {
        layer: Layer::Surface,
        stack: data.game.bag.slots[0].unwrap(),
        pos: [-16, 80],
        age: 42.,
        manual: true,
    });
    data.game.drops.push(DropSave {
        layer: Layer::Surface,
        stack: StackSave {
            item: Item::WoodAxe,
            count: 1,
            uses: 3,
        },
        pos: [16, 80],
        age: 4.,
        manual: true,
    });
    data.game.drops.push(DropSave {
        layer: Layer::Surface,
        stack: StackSave {
            item: Item::GoldAxe,
            count: 1,
            uses: 4,
        },
        pos: [48, 80],
        age: 4.,
        manual: true,
    });
    data.game.drops.push(DropSave {
        layer: Layer::Iron,
        stack: data.game.bag.slots[3].unwrap(),
        pos: [32, -80],
        age: 91.,
        manual: false,
    });
    data.game.livestock.next_id = 5;
    data.game.livestock.elapsed = 300.;
    data.game.livestock.animals.push(AnimalSave {
        layer: Layer::Surface,
        kind: Kind::Cow,
        pos: [40., 56.],
        hp: 4,
        rank: 0,
        home: [2, 3],
        roll: 42,
        care: CareSave {
            id: 5,
            anchor: [40, 56],
            fed_until: 350.,
            ready: 360.,
            adult: 100.,
            fleece: 0.,
        },
    });
    data.edits = vec![
        ChunkEditsSave {
            layer: Layer::Surface,
            chunk: [-1, 0],
            cleared: vec![[1, 2]],
            built: vec![BuiltSave {
                local: [3, 4],
                kind: Structure::Chest,
                over_floor: true,
            }],
            cultivated: vec![CultivatedSave {
                local: [5, 6],
                feature: Feature::Sapling,
            }],
            terrain: vec![TerrainSave {
                local: [7, 8],
                terrain: world::Terrain::Hole,
            }],
        },
        ChunkEditsSave {
            layer: Layer::Iron,
            chunk: [1, -1],
            cleared: vec![[7, 8]],
            built: vec![BuiltSave {
                local: [9, 10],
                kind: Structure::Torch,
                over_floor: false,
            }],
            cultivated: vec![],
            terrain: vec![],
        },
    ];
    data.clock.fraction = 0.25;
    data.clock.day = 7;
    data.weather.current.rain = 0.5;
    data.clouds.displacement = [15., -20.];
    data
}

#[test]
fn gameplay_state_round_trip_and_repeated_apply_do_not_duplicate() {
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let expected = rich_fixture();
    save_to_paths(&paths, &expected).unwrap();
    let loaded = load_from_paths(&paths).unwrap().unwrap().data;
    let mut world = World::new();
    let mut config = WorldConfig::default();
    let mut stream = Stream::default();
    let mut player = Player::default();
    let mut game = Game::default();
    let mut clock = WorldClock::default();
    let mut weather = Weather::default();
    let mut clouds = Clouds::default();
    let mut camera = Transform::default();
    for _ in 0..3 {
        apply_save(
            &loaded,
            &mut world.commands(),
            &mut config,
            &mut stream,
            &mut player,
            &mut game,
            &mut clock,
            &mut weather,
            &mut clouds,
            &mut camera,
        )
        .unwrap();
        world.flush();
        let actual = snapshot(&game, &player, &stream, &config, &clock, &weather, &clouds);
        assert_eq!(actual.world_id, expected.world_id);
        assert_eq!(actual.settings.seed, 123456);
        assert_eq!(actual.layer, expected.layer);
        assert_eq!(actual.player.feet, expected.player.feet);
        assert_eq!(
            ron::to_string(&actual.game).unwrap(),
            ron::to_string(&expected.game).unwrap()
        );
        assert_eq!(
            ron::to_string(&actual.edits).unwrap(),
            ron::to_string(&expected.edits).unwrap()
        );
        assert_eq!(actual.clock.day, 7);
        assert_eq!(actual.clock.fraction, 0.25);
        assert_eq!(actual.weather.current.rain, 0.5);
        assert_eq!(actual.clouds.displacement, [15., -20.]);
    }
}

#[test]
fn invalid_load_does_not_partially_apply() {
    let mut data = rich_fixture();
    data.game.bag.selected = 999;
    let mut world = World::new();
    let mut config = WorldConfig::default();
    let mut stream = Stream::default();
    let mut player = Player::default();
    let mut game = Game::default();
    let mut clock = WorldClock::default();
    let mut weather = Weather::default();
    let mut clouds = Clouds::default();
    let mut camera = Transform::default();
    let before = snapshot(&game, &player, &stream, &config, &clock, &weather, &clouds);
    assert!(
        apply_save(
            &data,
            &mut world.commands(),
            &mut config,
            &mut stream,
            &mut player,
            &mut game,
            &mut clock,
            &mut weather,
            &mut clouds,
            &mut camera
        )
        .is_err()
    );
    let after = snapshot(&game, &player, &stream, &config, &clock, &weather, &clouds);
    assert_eq!(
        ron::to_string(&before).unwrap(),
        ron::to_string(&after).unwrap()
    );
}

#[test]
#[ignore = "manual save/load measurement"]
fn measure_save_load() {
    use std::time::Instant;
    let dir = TestDir::new();
    let paths = SavePaths::beside_exe(&dir.0.join("game")).unwrap();
    let data = rich_fixture();
    let started = Instant::now();
    for _ in 0..20 {
        save_to_paths(&paths, &data).unwrap();
    }
    let save_elapsed = started.elapsed();
    let started = Instant::now();
    for _ in 0..20 {
        assert!(load_from_paths(&paths).unwrap().is_some());
    }
    let load_elapsed = started.elapsed();
    eprintln!(
        "bytes={} save_mean_ms={:.3} load_mean_ms={:.3} iterations=20",
        fs::metadata(&paths.save).unwrap().len(),
        save_elapsed.as_secs_f64() * 50.,
        load_elapsed.as_secs_f64() * 50.
    );
}
