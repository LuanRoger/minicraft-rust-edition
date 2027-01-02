//! Two-process save/load replay. The first pick is earned; the homestead is staged.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    rendering::presentation::Screen,
    save::{ChestSave, InventorySave, PlotSave, StackSave},
    streaming::WorldConfig,
    world::{Feature, Field, Layer, Structure, Terrain},
};

#[derive(Resource, Default)]
pub(super) struct Run {
    tick: u32,
    wait: u32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut commands: Commands,
    mut run: ResMut<Run>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut game: ResMut<Game>,
    mut stream: ResMut<Stream>,
    config: Res<WorldConfig>,
    state: Res<State<crate::lifecycle::AppState>>,
    store: Res<crate::save::SaveStore>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    keys.reset_all();
    if *state.get() == crate::lifecycle::AppState::Title && run.tick > 0 {
        let saved = crate::save::load_from_paths(store.paths().unwrap())
            .unwrap()
            .expect("Save and Exit did not write a world");
        assert!(
            saved
                .data
                .game
                .bag
                .slots
                .iter()
                .flatten()
                .any(|s| s.item == Item::Pick)
        );
        assert_eq!(saved.data.game.chests.len(), 1);
        assert_eq!(saved.data.game.farm.plots.len(), 1);
        assert!(!game.enabled, "title must not run gameplay");
        exit.write(AppExit::Success);
        return;
    }
    run.wait += 1;
    assert!(run.wait < 4000, "save replay stalled");
    if stream.loaded.len() != CAPACITY || stream.layer != config.layer {
        return;
    }
    run.wait = 0;
    run.tick += 1;
    let tick = run.tick;
    let writing = std::env::var("MINICRAFT_PLAY").as_deref() == Ok("save-write");
    let mut capture = |name: &str| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            false,
        );
    };
    if writing {
        match tick {
            1 => assert!(game.bag.slots.iter().all(Option::is_none)),
            12..=41 | 211..=225 => keys.press(KeyD),
            42..=140 | 226..=324 => {
                keys.press(ArrowUp);
                keys.press(Space);
            }
            150 => assert_eq!(game.bag.slots[0], Some(Stack::new(Item::Wood, 3))),
            151..=210 => keys.press(KeyW),
            345 => {
                assert_eq!(game.bag.slots[3], Some(Stack::new(Item::Stone, 3)));
                keys.press(KeyE);
            }
            356 => keys.press(Escape),
            370 => keys.press(Digit2),
            373 => keys.press(Space),
            380 => keys.press(KeyC),
            384 | 388 | 392 | 396 => keys.press(KeyS),
            405 => keys.press(Enter),
            411 => {
                assert!(
                    game.bag
                        .slots
                        .iter()
                        .flatten()
                        .any(|s| s.item == Item::Pick)
                );
                keys.press(Escape);
            }
            430 => {
                let at = build::plot(&mut stream);
                player.preview_at((at + IVec2::Y * 2) * 16 + 8);
                stream.build(at, Some(Structure::Chest));
                stream.build(at + IVec2::X, Some(Structure::Bench));
                stream.build(at + IVec2::new(-1, 0), Some(Structure::Torch));
                stream.cultivate(at + IVec2::new(2, 0), Some(Feature::Wet(Field::WheatLeaf)));
                let mut state = game.save_state(Layer::Surface);
                let mut inventory = InventorySave {
                    slots: vec![None; 36],
                    selected: 0,
                };
                inventory.slots[0] = Some(StackSave {
                    item: Item::Wood,
                    count: 12,
                    uses: 0,
                });
                state.chests.push(ChestSave {
                    layer: Layer::Surface,
                    cell: at.to_array(),
                    inventory,
                });
                state.farm.now = 100.;
                state.farm.plots.push(PlotSave {
                    cell: (at + IVec2::new(2, 0)).to_array(),
                    crop: Some(Item::Seeds),
                    planted: 20.,
                    rain_at_planting: 0.,
                    watered_until: 200.,
                    watered_seconds: 40.,
                    irrigated: false,
                    fertilized: false,
                });
                game.restore_state(&state, config.settings, Layer::Surface);
            }
            438 => {
                let stairs = stream
                    .nearest_stair(player.position(), Feature::StairsDown)
                    .unwrap();
                player.preview_at(stairs * 16 + 8);
            }
            441 => keys.press(KeyF),
            445 => {
                assert_eq!(stream.layer, Layer::Iron);
                let stairs = stream
                    .nearest_stair(player.position(), Feature::StairsUp)
                    .unwrap();
                stream.build(stairs + IVec2::X, Some(Structure::Torch));
                player.preview_at(stairs * 16 + 8);
            }
            448 => keys.press(KeyF),
            452 => {
                assert_eq!(stream.layer, Layer::Surface);
                let chest = IVec2::from_array(game.save_state(Layer::Surface).chests[0].cell);
                player.preview_at((chest + IVec2::Y * 2) * 16 + 8);
            }
            475 => capture("before-save"),
            485 => keys.press(Escape),
            490 => keys.press(ArrowDown),
            495 => keys.press(Enter),
            508 => capture("save-feedback"),
            515 | 519 | 523 => keys.press(ArrowDown),
            527 => keys.press(Enter),
            680 => panic!("Save and Exit did not return to title"),
            _ => (),
        }
    } else {
        match tick {
            1 => {
                let state = game.save_state(stream.layer);
                assert!(
                    state
                        .bag
                        .slots
                        .iter()
                        .flatten()
                        .any(|s| s.item == Item::Pick)
                );
                assert_eq!(state.chests.len(), 1);
                assert_eq!(state.chests[0].inventory.slots[0].unwrap().count, 12);
                assert_eq!(state.farm.plots.len(), 1);
                let chest = IVec2::from_array(state.chests[0].cell);
                assert_eq!(
                    stream.tile(chest).unwrap().structure(),
                    Some(Structure::Chest)
                );
                assert_eq!(
                    stream.tile(chest + IVec2::X).unwrap().structure(),
                    Some(Structure::Bench)
                );
            }
            20 => capture("restored-homestead"),
            30 => keys.press(KeyE),
            40 => capture("restored-inventory"),
            48 => keys.press(Escape),
            53 => {
                let chest = IVec2::from_array(game.save_state(Layer::Surface).chests[0].cell);
                let offset = [IVec2::Y, IVec2::X, IVec2::NEG_Y, IVec2::NEG_X]
                    .into_iter()
                    .find(|&offset| {
                        stream.tile(chest + offset).is_some_and(|tile| {
                            matches!(tile.terrain, Terrain::Grass | Terrain::Dirt)
                                && tile.feature.is_none()
                        })
                    })
                    .expect("dry access to staged chest");
                let mut position = player.save_state();
                position.feet = ((chest + offset) * 16 + 8).as_dvec2().to_array();
                position.facing = (-offset).to_array();
                player.restore_state(&position);
            }
            56 => keys.press(KeyR),
            60 => assert!(game.storage_open(), "staged chest did not open"),
            68 => capture("restored-container"),
            74 => keys.press(Escape),
            85 => {
                let stairs = stream
                    .nearest_stair(player.position(), Feature::StairsDown)
                    .unwrap();
                player.preview_at(stairs * 16 + 8);
            }
            88 => keys.press(KeyF),
            92 => {
                assert_eq!(stream.layer, Layer::Iron);
                assert!(
                    stream
                        .save_edits()
                        .iter()
                        .any(|edit| edit.layer == Layer::Iron && !edit.built.is_empty())
                );
            }
            110 => capture("restored-other-layer"),
            120 => keys.press(Escape),
            125 => keys.press(ArrowDown),
            130 => keys.press(ArrowDown),
            135 | 140 => keys.press(ArrowDown),
            145 => keys.press(Enter),
            320 => panic!("second Save and Exit did not return to title"),
            _ => (),
        }
    }
}
