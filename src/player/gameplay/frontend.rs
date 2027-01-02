//! Player-facing title navigation, rendered with the same bitmap art as the HUD.
use super::*;
use crate::{lifecycle::AppState, save::SaveStore};
use bevy::input::{ButtonState, keyboard::KeyboardInput};
use image::{RgbaImage, imageops};

const OPTIONS: [&str; 6] = [
    "CONTINUE",
    "NEW WORLD",
    "SETTINGS",
    "HOW TO PLAY",
    "CREDITS",
    "QUIT",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Screen {
    #[default]
    Main,
    NewWorld,
    Confirm,
    Settings,
    Help,
    Credits,
}

#[derive(Resource, Default, Clone, PartialEq)]
pub(crate) struct Menu {
    selected: usize,
    sub_selected: usize,
    can_continue: bool,
    pub(super) error: String,
    error_page: usize,
    screen: Screen,
    seed: String,
    editing: bool,
    previous_seed: String,
    page: usize,
    settings_menu: super::settings_menu::Menu,
}

impl Menu {
    pub(crate) fn input_context(&self) -> u8 {
        self.screen as u8 * 16
            + if self.screen == Screen::Settings {
                self.settings_menu.context()
            } else {
                2 * u8::from(self.editing) + u8::from(!self.error.is_empty())
            }
    }

    pub(super) fn fail(&mut self, error: impl Into<String>) {
        self.screen = Screen::Main;
        self.error = error.into();
        self.error_page = 0;
    }
}

fn random_seed() -> i32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let n = time.wrapping_add(
        SERIAL
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9e37_79b9),
    );
    (n as i32).min(*crate::world::SEEDS.end())
}

fn another_seed(previous: Option<i32>) -> i32 {
    let next = random_seed();
    if Some(next) == previous {
        if next == *crate::world::SEEDS.end() {
            next - 1
        } else {
            next + 1
        }
    } else {
        next
    }
}

#[derive(Component)]
pub(super) struct Frontend;

pub(super) fn setup(
    mut commands: Commands,
    screen: Single<Entity, With<crate::rendering::presentation::Screen>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((
        Frontend,
        UiTargetCamera(*screen),
        GlobalZIndex(200),
        ImageNode::new(images.add(hud::texture(RgbaImage::new(480, 270)))),
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..default()
        },
    ));
}

pub(crate) fn enter(mut menu: ResMut<Menu>, store: Res<SaveStore>) {
    menu.can_continue = has_save(&store);
    menu.selected = usize::from(!menu.can_continue);
    menu.screen = Screen::Main;
    menu.editing = false;
}

pub(super) fn render_failure(
    state: Res<State<AppState>>,
    stream: Res<crate::streaming::Stream>,
    ready: Res<crate::rendering::readiness::Readiness>,
    mut menu: ResMut<Menu>,
    mut reported: Local<Option<u32>>,
) {
    if *state.get() == AppState::Title
        && ready.failed(stream.revision)
        && *reported != Some(stream.revision)
    {
        menu.fail("Renderer initialization failed; check the graphics settings");
        *reported = Some(stream.revision);
    }
}

fn has_save(store: &SaveStore) -> bool {
    store.paths().map_or(true, |paths| {
        paths.save.try_exists().unwrap_or(true) || paths.backup.try_exists().unwrap_or(true)
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn input(
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    keys: Res<Buttons>,
    controls: Res<Controls>,
    mut menu: ResMut<Menu>,
    mut game: ResMut<Game>,
    store: Res<SaveStore>,
    mut loading: ResMut<super::loading::Loading>,
    mut settings: ResMut<crate::settings::Store>,
    mut audio: ResMut<crate::audio::Settings>,
    mut display_test: ResMut<crate::settings::DisplayTest>,
    mut typed: MessageReader<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    let events: Vec<_> = typed.read().cloned().collect();
    if *state.get() != AppState::Title {
        return;
    }
    if !menu.error.is_empty() {
        let count = hud::wrap_text(&menu.error, 40, usize::MAX)
            .len()
            .div_ceil(7)
            .max(1);
        let change = i32::from(keys.just_pressed(Action::Right))
            - i32::from(keys.just_pressed(Action::Left));
        menu.error_page = (menu.error_page as i32 + change).clamp(0, count as i32 - 1) as usize;
        if keys.just_pressed(Action::Cancel) || keys.just_pressed(Action::Confirm) {
            menu.error.clear();
            menu.error_page = 0;
        }
        return;
    }
    if menu.editing {
        for event in events {
            if event.state != ButtonState::Pressed {
                continue;
            }
            if event.key_code == KeyCode::Backspace {
                menu.seed.pop();
            } else if let Some(text) = event.text {
                for c in text.chars() {
                    if (c.is_ascii_digit() || c == '-' && menu.seed.is_empty())
                        && menu.seed.len() < 11
                    {
                        menu.seed.push(c);
                    }
                }
            }
        }
        if keys.just_pressed(Action::Cancel) {
            menu.seed = menu.previous_seed.clone();
            menu.editing = false;
        } else if keys.just_pressed(Action::Confirm) {
            menu.editing = false;
        }
        return;
    }
    if menu.screen == Screen::Settings {
        match menu
            .settings_menu
            .input(&keys, &mut settings, &mut audio, &mut display_test)
        {
            Ok(super::settings_menu::Outcome::Close) => menu.screen = Screen::Main,
            Ok(super::settings_menu::Outcome::Changed) => {
                game.sound(crate::audio::Sound::Select, None)
            }
            Ok(super::settings_menu::Outcome::None) => {}
            Err(error) => menu.error = error,
        }
        return;
    }
    let direction =
        i32::from(keys.just_pressed(Action::Down)) - i32::from(keys.just_pressed(Action::Up));
    if direction != 0 {
        match menu.screen {
            Screen::Main => loop {
                menu.selected =
                    (menu.selected as i32 + direction).rem_euclid(OPTIONS.len() as i32) as usize;
                if menu.selected != 0 || menu.can_continue {
                    break;
                }
            },
            Screen::NewWorld => {
                menu.sub_selected = (menu.sub_selected as i32 + direction).rem_euclid(4) as usize;
            }
            Screen::Settings => unreachable!(),
            Screen::Confirm => menu.sub_selected = 1 - menu.sub_selected,
            Screen::Help | Screen::Credits => {
                let documents = if menu.screen == Screen::Help {
                    super::text::HELP
                } else {
                    super::text::CREDITS
                };
                let count = super::text::pages(documents, controls.device, 320, 8).len();
                menu.page = (menu.page as i32 + direction).clamp(0, count as i32 - 1) as usize;
            }
        }
        menu.error.clear();
        game.sound(crate::audio::Sound::Select, None);
    }
    if keys.just_pressed(Action::Cancel) && menu.screen != Screen::Main {
        menu.screen = if menu.screen == Screen::Confirm {
            menu.sub_selected = 2;
            Screen::NewWorld
        } else {
            Screen::Main
        };
        menu.error.clear();
        return;
    }
    if matches!(menu.screen, Screen::Help | Screen::Credits) {
        let change = i32::from(keys.just_pressed(Action::Right))
            - i32::from(keys.just_pressed(Action::Left));
        if change != 0 {
            let documents = if menu.screen == Screen::Help {
                super::text::HELP
            } else {
                super::text::CREDITS
            };
            let count = super::text::pages(documents, controls.device, 320, 8).len();
            menu.page = (menu.page as i32 + change).clamp(0, count as i32 - 1) as usize;
            game.sound(crate::audio::Sound::Select, None);
        }
        return;
    }
    if keys.just_pressed(Action::Confirm) {
        game.sound(crate::audio::Sound::Confirm, None);
        match menu.screen {
            Screen::Main => match menu.selected {
                0 if menu.can_continue => match loading.continuing(&store) {
                    Ok(()) => {
                        menu.error.clear();
                        next.set(AppState::Loading);
                    }
                    Err(error) => menu.error = error,
                },
                1 => {
                    menu.seed = random_seed().to_string();
                    menu.sub_selected = 2;
                    menu.screen = Screen::NewWorld;
                    menu.error.clear();
                }
                2 => {
                    menu.settings_menu = default();
                    menu.screen = Screen::Settings;
                    menu.error = settings.error.clone().unwrap_or_default();
                }
                3 => {
                    menu.page = 0;
                    menu.screen = Screen::Help;
                }
                4 => {
                    menu.page = 0;
                    menu.screen = Screen::Credits;
                }
                5 => {
                    exit.write(AppExit::Success);
                }
                _ => {}
            },
            Screen::NewWorld => match menu.sub_selected {
                0 => {
                    menu.previous_seed = std::mem::take(&mut menu.seed);
                    menu.editing = true;
                }
                1 => menu.seed = another_seed(menu.seed.parse().ok()).to_string(),
                2 => match menu.seed.parse::<i32>() {
                    Ok(seed) if crate::world::SEEDS.contains(&seed) => {
                        if has_save(&store) {
                            menu.can_continue = true;
                            menu.sub_selected = 1;
                            menu.screen = Screen::Confirm;
                        } else {
                            match loading.new_world(&store, seed, false) {
                                Ok(()) => next.set(AppState::Loading),
                                Err(error) => menu.error = error,
                            }
                        }
                    }
                    _ => menu.error = "INVALID SEED".into(),
                },
                _ => menu.screen = Screen::Main,
            },
            Screen::Confirm if menu.sub_selected == 0 => {
                let seed = menu.seed.parse().expect("confirmed validated seed");
                match loading.new_world(&store, seed, true) {
                    Ok(()) => next.set(AppState::Loading),
                    Err(error) => menu.error = error,
                }
            }
            Screen::Confirm => {
                menu.screen = Screen::NewWorld;
                menu.sub_selected = 2;
            }
            Screen::Settings => unreachable!(),
            Screen::Help | Screen::Credits => {}
        }
    }
}

type RenderSnapshot = (
    Menu,
    input::Device,
    UVec2,
    f32,
    AppState,
    (usize, usize),
    bool,
    crate::settings::Preferences,
    bool,
    bool,
    u32,
    Option<u32>,
);

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    state: Res<State<AppState>>,
    menu: Res<Menu>,
    controls: Res<Controls>,
    loading: Res<super::loading::Loading>,
    settings: Res<crate::settings::Store>,
    display_test: Res<crate::settings::DisplayTest>,
    reflection: Option<Res<crate::rendering::reflection::Frame>>,
    gi: Option<Res<crate::lighting::gi::Frame>>,
    particles: Option<Res<crate::rendering::particles::Settings>>,
    grid: crate::rendering::presentation::Grid,
    mut art: ResMut<hud::Art>,
    mut images: ResMut<Assets<Image>>,
    mut node: Single<(&mut Node, &ImageNode), With<Frontend>>,
    mut logo: Local<Option<RgbaImage>>,
    mut last: Local<Option<RenderSnapshot>>,
) {
    let (size, dpi) = grid.screen();
    let snapshot = (
        menu.clone(),
        controls.device,
        size,
        dpi,
        *state.get(),
        loading.progress,
        loading.committed,
        settings.preferences,
        reflection.as_ref().is_some_and(|frame| frame.supported),
        gi.as_ref().is_some_and(|frame| frame.supported),
        particles.as_ref().map_or(0, |p| p.effective_capacity()),
        display_test
            .pending
            .map(|_| display_test.seconds.ceil() as u32),
    );
    if last.as_ref() == Some(&snapshot) {
        return;
    }
    *last = Some(snapshot);
    let (node, image) = &mut *node;
    if matches!(state.get(), AppState::Gameplay | AppState::Pause) {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let scale = (size.x / 480).min(size.y / 270).max(1);
    let unit = |v: u32| px((v * scale) as f32 / dpi);
    node.width = unit(480);
    node.height = unit(270);
    node.left = px((size.x.saturating_sub(480 * scale) / 2) as f32 / dpi);
    node.top = px((size.y.saturating_sub(270 * scale) / 2) as f32 / dpi);
    art.device = controls.device;
    let mut out = RgbaImage::new(480, 270);
    let logo = logo.get_or_insert_with(|| {
        imageops::resize(
            &hud::decode(include_bytes!("../../../assets/title.png")),
            240,
            48,
            imageops::FilterType::Nearest,
        )
    });
    imageops::overlay(&mut out, logo, 120, 16);
    if *state.get() == AppState::Loading {
        hud::panel(&mut out, 140, 90, 200, 64);
        let label = if loading.committed {
            "PREPARING GRAPHICS"
        } else if loading.progress.1 == 0 {
            "LOADING WORLD"
        } else {
            "GENERATING WORLD"
        };
        art.text(&mut out, 155, 101, label, hud::GOLD);
        if loading.committed {
            art.text(&mut out, 155, 124, "[Cancel] BACK", hud::DIM);
        } else {
            art.loading_bar(&mut out, 196, 120, loading.progress.0, loading.progress.1);
        }
        if loading.progress.1 != 0 && !loading.committed {
            art.text(
                &mut out,
                211,
                136,
                &format!("{}/{}", loading.progress.0, loading.progress.1),
                hud::DIM,
            );
        }
    } else if !menu.error.is_empty() {
        let lines = hud::wrap_text(&menu.error, 40, usize::MAX);
        let count = lines.len().div_ceil(7).max(1);
        let page = menu.error_page.min(count - 1);
        let visible = lines.len().saturating_sub(page * 7).clamp(1, 7);
        let height = 52 + visible as u32 * 14;
        let top = 72 + (166 - height) / 2;
        hud::panel(&mut out, 64, top, 352, height);
        art.text(&mut out, 80, top + 10, "ERROR", hud::RED);
        hud::fill(&mut out, 78, top + 22, 324, 1, hud::EDGE);
        for (i, line) in lines.iter().skip(page * 7).take(7).enumerate() {
            art.text(&mut out, 80, top + 31 + i as u32 * 14, line, hud::TEXT);
        }
        if count > 1 {
            art.text(
                &mut out,
                80,
                top + height - 18,
                "[Left] [Right] PAGE  [Cancel] BACK",
                hud::DIM,
            );
            art.text(
                &mut out,
                360,
                top + height - 18,
                &format!("{}/{}", page + 1, count),
                hud::GOLD,
            );
        } else {
            art.text(&mut out, 80, top + height - 18, "[Cancel] BACK", hud::DIM);
        }
    } else {
        match menu.screen {
            Screen::Main => {
                hud::panel(&mut out, 151, 73, 178, 159);
                art.text(&mut out, 165, 82, "MAIN MENU", hud::GOLD);
                hud::fill(&mut out, 163, 94, 154, 1, hud::EDGE);
                for (i, label) in OPTIONS.iter().enumerate() {
                    let y = 102 + i as u32 * 17;
                    let active = i == menu.selected;
                    if active {
                        hud::fill(&mut out, 160, y - 3, 160, 14, hud::SLOT);
                        hud::fill(&mut out, 160, y - 3, 2, 14, hud::GOLD);
                    }
                    let color = if i == 0 && !menu.can_continue {
                        hud::DIM
                    } else if active {
                        hud::GOLD
                    } else {
                        hud::TEXT
                    };
                    art.text(&mut out, 169, y, label, color);
                }
                art.text(&mut out, 164, 212, "[Confirm] SELECT", hud::DIM);
            }
            Screen::Settings => {
                let (heading, labels) = menu.settings_menu.labels(
                    settings.preferences,
                    reflection.as_ref().is_some_and(|frame| frame.supported),
                    gi.as_ref().is_some_and(|frame| frame.supported),
                    particles.as_ref().map_or(0, |p| p.effective_capacity()),
                    &display_test,
                );
                let height = 38 + labels.len() as u32 * 17;
                hud::panel(&mut out, 64, 73, 352, height);
                art.text(&mut out, 76, 82, heading, hud::GOLD);
                hud::fill(&mut out, 74, 94, 332, 1, hud::EDGE);
                for (i, label) in labels.iter().enumerate() {
                    let y = 103 + i as u32 * 17;
                    let active = display_test.pending.is_none() && i == menu.settings_menu.selected;
                    if active {
                        hud::fill(&mut out, 73, y - 3, 334, 14, hud::SLOT);
                        hud::fill(&mut out, 73, y - 3, 2, 14, hud::GOLD);
                    }
                    art.text(
                        &mut out,
                        83,
                        y,
                        label,
                        if active { hud::GOLD } else { hud::TEXT },
                    );
                    if active && menu.settings_menu.adjustable() {
                        art.text(&mut out, 376, y, "< >", hud::DIM);
                    }
                }
            }
            Screen::NewWorld => {
                hud::panel(&mut out, 100, 73, 280, 132);
                let (heading, labels) = (
                    "NEW WORLD",
                    vec![
                        format!(
                            "SEED  {}",
                            if menu.editing && menu.seed.is_empty() {
                                "?"
                            } else {
                                &menu.seed
                            }
                        ),
                        "RANDOMIZE SEED".to_owned(),
                        "CREATE WORLD".to_owned(),
                        "BACK".to_owned(),
                    ],
                );
                art.text(&mut out, 112, 82, heading, hud::GOLD);
                hud::fill(&mut out, 110, 94, 260, 1, hud::EDGE);
                for (i, label) in labels.iter().enumerate() {
                    let y = 103 + i as u32 * 20;
                    let active = i == menu.sub_selected;
                    if active {
                        hud::fill(&mut out, 109, y - 3, 262, 14, hud::SLOT);
                        hud::fill(&mut out, 109, y - 3, 2, 14, hud::GOLD);
                    }
                    art.text(
                        &mut out,
                        119,
                        y,
                        label,
                        if active { hud::GOLD } else { hud::TEXT },
                    );
                }
                let prompt = if menu.editing {
                    "ENTER NUMERIC SEED"
                } else {
                    "[Confirm] SELECT  [Cancel] BACK"
                };
                art.text(&mut out, 112, 188, prompt, hud::DIM);
            }
            Screen::Confirm => {
                hud::panel(&mut out, 72, 73, 336, 151);
                art.text(&mut out, 84, 83, "CREATE NEW WORLD?", hud::GOLD);
                art.text(
                    &mut out,
                    84,
                    103,
                    "EXISTING SAVE WILL BE ARCHIVED.",
                    hud::TEXT,
                );
                art.text(
                    &mut out,
                    84,
                    119,
                    "UNSAVED WORLD DOES NOT REPLACE IT.",
                    hud::DIM,
                );
                for (i, label) in ["CREATE WORLD", "CANCEL"].iter().enumerate() {
                    let y = 145 + i as u32 * 20;
                    let active = i == menu.sub_selected;
                    if active {
                        hud::fill(&mut out, 82, y - 3, 170, 14, hud::SLOT);
                    }
                    art.text(
                        &mut out,
                        91,
                        y,
                        label,
                        if active { hud::GOLD } else { hud::TEXT },
                    );
                }
                art.text(
                    &mut out,
                    84,
                    205,
                    "[Confirm] SELECT  [Cancel] BACK",
                    hud::DIM,
                );
            }
            Screen::Help | Screen::Credits => {
                hud::panel(&mut out, 64, 72, 352, 166);
                let documents = if menu.screen == Screen::Help {
                    super::text::HELP
                } else {
                    super::text::CREDITS
                };
                let pages = super::text::pages(documents, controls.device, 320, 8);
                let page = menu.page.min(pages.len() - 1);
                super::text::draw(&art, &mut out, &pages[page], 80, 83);
                art.text(
                    &mut out,
                    80,
                    222,
                    "[Left] [Right] PAGE  [Cancel] BACK",
                    hud::DIM,
                );
                art.text(
                    &mut out,
                    360,
                    222,
                    &format!("{}/{}", page + 1, pages.len()),
                    hud::GOLD,
                );
            }
        }
    }
    images.get_mut(&image.image).unwrap().data = Some(out.into_raw());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{input::InputPlugin, state::app::StatesPlugin};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let root = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
            let path = root.join(format!(
                "minicraft-menu-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl std::ops::Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn app(dir: &TestDir) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InputPlugin))
            .init_state::<AppState>()
            .init_resource::<Menu>()
            .init_resource::<Game>()
            .init_resource::<Controls>()
            .init_resource::<Buttons>()
            .init_resource::<super::super::loading::Loading>()
            .init_resource::<crate::audio::Settings>()
            .init_resource::<crate::settings::DisplayTest>()
            .insert_resource(crate::settings::Store::open(Ok(dir.0.join("settings.ron"))))
            .insert_resource(SaveStore(Ok(crate::save::SavePaths::in_dir(
                dir.0.join("saves"),
            ))))
            .add_systems(Startup, enter)
            .add_systems(Update, input);
        app.update();
        app
    }

    fn press(app: &mut App, action: Action) {
        let mut buttons = app.world_mut().resource_mut::<Buttons>();
        buttons.reset_all();
        buttons.press(action);
        app.update();
    }

    #[test]
    fn continue_availability_and_seed_validation() {
        let dir = TestDir::new();
        let mut app = app(&dir);
        assert!(!app.world().resource::<Menu>().can_continue);
        assert_eq!(app.world().resource::<Menu>().selected, 1);
        press(&mut app, Action::Confirm);
        assert_eq!(app.world().resource::<Menu>().screen, Screen::NewWorld);
        assert!(
            crate::world::SEEDS
                .contains(&app.world().resource::<Menu>().seed.parse::<i32>().unwrap())
        );
        let previous = app.world().resource::<Menu>().seed.clone();
        app.world_mut().resource_mut::<Menu>().sub_selected = 1;
        press(&mut app, Action::Confirm);
        assert_ne!(app.world().resource::<Menu>().seed, previous);
        app.world_mut().resource_mut::<Menu>().sub_selected = 2;
        app.world_mut().resource_mut::<Menu>().seed = i32::MAX.to_string();
        press(&mut app, Action::Confirm);
        assert_eq!(app.world().resource::<Menu>().error, "INVALID SEED");
        assert!(!dir.0.join("saves").exists());
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Title
        );
    }

    #[test]
    fn existing_save_requires_confirmation_and_cancel_preserves_it() {
        let dir = TestDir::new();
        let saves = dir.0.join("saves");
        fs::create_dir(&saves).unwrap();
        fs::write(saves.join("world.ron"), b"original corrupt save").unwrap();
        let mut app = app(&dir);
        assert!(app.world().resource::<Menu>().can_continue);
        press(&mut app, Action::Down);
        press(&mut app, Action::Confirm);
        press(&mut app, Action::Confirm);
        assert_eq!(app.world().resource::<Menu>().screen, Screen::Confirm);
        assert_eq!(app.world().resource::<Menu>().sub_selected, 1);
        press(&mut app, Action::Cancel);
        assert_eq!(app.world().resource::<Menu>().screen, Screen::NewWorld);
        assert_eq!(app.world().resource::<Menu>().sub_selected, 2);
        assert_eq!(
            fs::read(saves.join("world.ron")).unwrap(),
            b"original corrupt save"
        );
        assert!(!saves.join("archive-000001").exists());
    }

    #[test]
    fn restore_back_keeps_main_selection() {
        let dir = TestDir::new();
        let mut app = app(&dir);
        press(&mut app, Action::Down);
        press(&mut app, Action::Confirm);
        assert_eq!(app.world().resource::<Menu>().screen, Screen::Settings);
        press(&mut app, Action::Cancel);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.screen, Screen::Main);
        assert_eq!(menu.selected, 2);
    }
}
