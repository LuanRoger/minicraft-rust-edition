//! Shared player-facing settings navigation for the title and pause menus.
use super::input::{Action, Buttons};
use crate::settings::{
    self, DisplayTest, FrameLimit, Glyphs, Graphics, Illumination, Preset, Reflection, Resolution,
    Shadows, Waves, WindowMode,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Root,
    Display,
    Graphics,
    Water,
    Lighting,
    Environment,
    Particles,
    Post,
    Audio,
    Controls,
    Bindings,
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Menu {
    page: Page,
    pub selected: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    None,
    Changed,
    Close,
}

fn cycle<T: Copy + PartialEq>(value: T, options: &[T], direction: i32) -> T {
    let index = options.iter().position(|item| *item == value).unwrap_or(0) as i32;
    options[(index + direction).rem_euclid(options.len() as i32) as usize]
}

fn on(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

fn name(value: impl std::fmt::Debug) -> String {
    format!("{value:?}").to_uppercase()
}

impl Menu {
    pub fn context(&self) -> u8 {
        self.page as u8
    }

    pub fn adjustable(&self) -> bool {
        match self.page {
            Page::Display => self.selected < 6,
            Page::Graphics => self.selected == 0,
            Page::Water => self.selected < 4,
            Page::Lighting => self.selected < 5,
            Page::Environment | Page::Particles => self.selected < 2,
            Page::Post => self.selected < 2,
            Page::Audio => self.selected < 5,
            Page::Controls => self.selected < 3,
            Page::Root | Page::Bindings => false,
        }
    }

    fn parent(&mut self) -> bool {
        self.page = match self.page {
            Page::Root => return true,
            Page::Water | Page::Lighting | Page::Environment | Page::Particles | Page::Post => {
                Page::Graphics
            }
            Page::Bindings => Page::Controls,
            _ => Page::Root,
        };
        self.selected = 0;
        false
    }

    pub fn labels(
        &self,
        prefs: settings::Preferences,
        reflection_supported: bool,
        gi_supported: bool,
        particle_capacity: u32,
        test: &DisplayTest,
    ) -> (&'static str, Vec<String>) {
        if test.pending.is_some() {
            return (
                "KEEP DISPLAY?",
                vec![
                    format!("REVERT IN {} SEC", test.seconds.ceil() as u32),
                    "[Confirm] KEEP".into(),
                    "[Cancel] REVERT".into(),
                ],
            );
        }
        let d = prefs.display;
        let g = prefs.graphics;
        let c = prefs.controls;
        let (heading, mut rows): (&'static str, Vec<String>) = match self.page {
            Page::Root => (
                "SETTINGS",
                [
                    "DISPLAY",
                    "GRAPHICS",
                    "AUDIO",
                    "CONTROLS",
                    "RESTORE DEFAULTS",
                ]
                .map(String::from)
                .to_vec(),
            ),
            Page::Display => (
                "DISPLAY",
                vec![
                    format!("MODE  {}", name(d.mode)),
                    format!(
                        "RESOLUTION  {}{}",
                        match d.resolution {
                            Resolution::Small => "480X270",
                            Resolution::Medium => "1280X720",
                            Resolution::Large => "1920X1080",
                        },
                        if d.mode == WindowMode::Borderless {
                            " (WINDOWED)"
                        } else {
                            ""
                        }
                    ),
                    format!("VSYNC  {}", on(d.vsync)),
                    format!(
                        "FRAME LIMIT  {}",
                        d.frame_limit
                            .fps()
                            .map_or("UNLIMITED".into(), |v| v.to_string())
                    ),
                    format!("WORLD ZOOM  {}", d.zoom),
                    format!("HUD SCALE  {}X", d.hud_scale),
                ],
            ),
            Page::Graphics => (
                "GRAPHICS",
                vec![
                    format!("PRESET  {}", name(g.named())),
                    "WATER".into(),
                    "LIGHTING AND SHADOWS".into(),
                    "ENVIRONMENT".into(),
                    "PARTICLES".into(),
                    "POST-PROCESSING".into(),
                ],
            ),
            Page::Water => (
                "WATER",
                vec![
                    format!(
                        "REFLECTION  {}{}",
                        name(g.reflection),
                        if g.reflection == Reflection::Hardware && !reflection_supported {
                            " (ENVIRONMENT)"
                        } else {
                            ""
                        }
                    ),
                    format!("REFRACTION  {}", on(g.refraction)),
                    format!("CAUSTICS  {}", on(g.caustics)),
                    format!("WAVES  {}", name(g.waves)),
                ],
            ),
            Page::Lighting => (
                "LIGHTING",
                vec![
                    format!(
                        "GI  {}{}",
                        if g.illumination == Illumination::OneBounce {
                            "ONE BOUNCE"
                        } else {
                            "DIRECT"
                        },
                        if g.illumination == Illumination::OneBounce && !gi_supported {
                            " (DIRECT)"
                        } else {
                            ""
                        }
                    ),
                    format!("OBJECT SHADOWS  {}", name(g.shadows)),
                    format!("CLOUD SHADOWS  {}", on(g.cloud_shadows)),
                    format!("NORMAL MAPS  {}", on(g.normals)),
                    format!("LOCAL OCCLUSION  {}", on(g.local_occlusion)),
                ],
            ),
            Page::Environment => (
                "ENVIRONMENT",
                vec![
                    format!("MIST  {}", on(g.mist)),
                    format!("LIGHT SCATTERING  {}", on(g.scattering)),
                ],
            ),
            Page::Particles => (
                "PARTICLES",
                vec![
                    format!(
                        "CAPACITY  {}{}",
                        g.particle_capacity,
                        if particle_capacity == 0 {
                            " (OFF)"
                        } else if particle_capacity < g.particle_capacity {
                            " (LIMITED)"
                        } else {
                            ""
                        }
                    ),
                    format!("DENSITY  {}%", g.particle_density),
                ],
            ),
            Page::Post => (
                "POST-PROCESSING",
                vec![
                    format!("BLOOM  {}", on(g.bloom)),
                    format!("COLOR GRADING  {}", on(g.grading)),
                ],
            ),
            Page::Audio => (
                "AUDIO",
                vec![
                    format!("MASTER  {:3}%", (prefs.master * 100.).round() as u32),
                    format!("MUSIC  {:3}%", (prefs.music * 100.).round() as u32),
                    format!("EFFECTS  {:3}%", (prefs.effects * 100.).round() as u32),
                    format!("AMBIENCE  {:3}%", (prefs.ambience * 100.).round() as u32),
                    format!("INTERFACE  {:3}%", (prefs.interface * 100.).round() as u32),
                ],
            ),
            Page::Controls => (
                "CONTROLS",
                vec![
                    format!("MOVEMENT DEADZONE  {}%", c.movement_deadzone),
                    format!("AIM DEADZONE  {}%", c.aim_deadzone),
                    format!("GLYPHS  {}", name(c.glyphs)),
                    "VIEW BINDINGS".into(),
                ],
            ),
            Page::Bindings => (
                "BINDINGS",
                vec![
                    "[Move] MOVE  [Aim] AIM".into(),
                    "[Use] USE  [Interact] INTERACT".into(),
                    "[Bag] BAG  [Craft] CRAFT".into(),
                    "[Travel] TRAVEL  [Pause] PAUSE".into(),
                    "[Sprint] SPRINT  [Drop] DROP".into(),
                    "[Remove] REMOVE  [Unequip] UNEQUIP".into(),
                    "[ZoomOut] [ZoomIn] ZOOM  [ZoomReset] RESET".into(),
                    "1-6 QUICK SLOTS".into(),
                ],
            ),
        };
        rows.push("BACK".into());
        (heading, rows)
    }

    pub fn input(
        &mut self,
        keys: &Buttons,
        store: &mut settings::Store,
        audio: &mut crate::audio::Settings,
        test: &mut DisplayTest,
    ) -> Result<Outcome, String> {
        if test.pending.is_some() {
            if keys.just_pressed(Action::Cancel) {
                test.pending = None;
                return Ok(Outcome::Changed);
            }
            if keys.just_pressed(Action::Confirm) {
                let mut preferences = store.preferences;
                preferences.display = test.pending.take().unwrap();
                store.save(preferences)?;
                return Ok(Outcome::Changed);
            }
            return Ok(Outcome::None);
        }
        if keys.just_pressed(Action::Cancel) {
            return Ok(if self.parent() {
                Outcome::Close
            } else {
                Outcome::Changed
            });
        }
        let count = self
            .labels(
                store.preferences,
                true,
                true,
                store.preferences.graphics.particle_capacity,
                test,
            )
            .1
            .len();
        let vertical =
            i32::from(keys.just_pressed(Action::Down)) - i32::from(keys.just_pressed(Action::Up));
        if vertical != 0 {
            self.selected = (self.selected as i32 + vertical).rem_euclid(count as i32) as usize;
            return Ok(Outcome::Changed);
        }
        let confirm = keys.just_pressed(Action::Confirm);
        if confirm && self.selected == count - 1 {
            return Ok(if self.parent() {
                Outcome::Close
            } else {
                Outcome::Changed
            });
        }
        if confirm {
            let page = match (self.page, self.selected) {
                (Page::Root, 0) => Some(Page::Display),
                (Page::Root, 1) => Some(Page::Graphics),
                (Page::Root, 2) => Some(Page::Audio),
                (Page::Root, 3) => Some(Page::Controls),
                (Page::Graphics, 1) => Some(Page::Water),
                (Page::Graphics, 2) => Some(Page::Lighting),
                (Page::Graphics, 3) => Some(Page::Environment),
                (Page::Graphics, 4) => Some(Page::Particles),
                (Page::Graphics, 5) => Some(Page::Post),
                (Page::Controls, 3) => Some(Page::Bindings),
                _ => None,
            };
            if let Some(page) = page {
                self.page = page;
                self.selected = 0;
                return Ok(Outcome::Changed);
            }
            if self.page == Page::Root && self.selected == 4 {
                settings::change_audio(store, audio, 0, 0, true)?;
                return Ok(Outcome::Changed);
            }
        }
        let direction = i32::from(keys.just_pressed(Action::Right))
            - i32::from(keys.just_pressed(Action::Left));
        let direction = if direction == 0 && confirm {
            1
        } else {
            direction
        };
        if direction == 0 || self.page == Page::Bindings || self.page == Page::Root {
            return Ok(Outcome::None);
        }
        if self.page == Page::Audio && self.selected < 5 {
            settings::change_audio(store, audio, self.selected, direction, false)?;
            return Ok(Outcome::Changed);
        }
        let mut prefs = store.preferences;
        let display = &mut prefs.display;
        let graphics = &mut prefs.graphics;
        match (self.page, self.selected) {
            (Page::Display, 0) => {
                display.mode = cycle(
                    display.mode,
                    &[WindowMode::Windowed, WindowMode::Borderless],
                    direction,
                )
            }
            (Page::Display, 1) if display.mode == WindowMode::Windowed => {
                display.resolution = cycle(
                    display.resolution,
                    &[Resolution::Small, Resolution::Medium, Resolution::Large],
                    direction,
                )
            }
            (Page::Display, 2) => display.vsync = !display.vsync,
            (Page::Display, 3) => {
                display.frame_limit = cycle(
                    display.frame_limit,
                    &[
                        FrameLimit::Fps30,
                        FrameLimit::Fps60,
                        FrameLimit::Fps120,
                        FrameLimit::Unlimited,
                    ],
                    direction,
                )
            }
            (Page::Display, 4) => display.zoom = (display.zoom + direction).clamp(-1, 2),
            (Page::Display, 5) => display.hud_scale = cycle(display.hud_scale, &[1, 2], direction),
            (Page::Graphics, 0) => {
                let selected = if graphics.named() == Preset::Custom {
                    if direction > 0 {
                        Preset::Low
                    } else {
                        Preset::High
                    }
                } else {
                    cycle(
                        graphics.named(),
                        &[Preset::Low, Preset::Medium, Preset::High],
                        direction,
                    )
                };
                *graphics = Graphics::preset(selected);
            }
            (Page::Water, 0) => {
                graphics.reflection = cycle(
                    graphics.reflection,
                    &[Reflection::Environment, Reflection::Hardware],
                    direction,
                )
            }
            (Page::Water, 1) => graphics.refraction = !graphics.refraction,
            (Page::Water, 2) => graphics.caustics = !graphics.caustics,
            (Page::Water, 3) => {
                graphics.waves = cycle(graphics.waves, &[Waves::Simplified, Waves::Full], direction)
            }
            (Page::Lighting, 0) => {
                graphics.illumination = cycle(
                    graphics.illumination,
                    &[Illumination::Direct, Illumination::OneBounce],
                    direction,
                )
            }
            (Page::Lighting, 1) => {
                graphics.shadows = cycle(
                    graphics.shadows,
                    &[Shadows::Contact, Shadows::Projected],
                    direction,
                )
            }
            (Page::Lighting, 2) => graphics.cloud_shadows = !graphics.cloud_shadows,
            (Page::Lighting, 3) => graphics.normals = !graphics.normals,
            (Page::Lighting, 4) => graphics.local_occlusion = !graphics.local_occlusion,
            (Page::Environment, 0) => graphics.mist = !graphics.mist,
            (Page::Environment, 1) => graphics.scattering = !graphics.scattering,
            (Page::Particles, 0) => {
                graphics.particle_capacity = cycle(
                    graphics.particle_capacity,
                    &[8_192, 32_768, 65_536],
                    direction,
                )
            }
            (Page::Particles, 1) => {
                graphics.particle_density =
                    ((i32::from(graphics.particle_density) + 5 * direction).clamp(0, 100)) as u8
            }
            (Page::Post, 0) => graphics.bloom = !graphics.bloom,
            (Page::Post, 1) => graphics.grading = !graphics.grading,
            (Page::Controls, 0) => {
                prefs.controls.movement_deadzone =
                    (i32::from(prefs.controls.movement_deadzone) + 5 * direction).clamp(0, 80) as u8
            }
            (Page::Controls, 1) => {
                prefs.controls.aim_deadzone =
                    (i32::from(prefs.controls.aim_deadzone) + 5 * direction).clamp(0, 80) as u8
            }
            (Page::Controls, 2) => {
                prefs.controls.glyphs = cycle(
                    prefs.controls.glyphs,
                    &[Glyphs::Automatic, Glyphs::Xbox, Glyphs::PlayStation],
                    direction,
                )
            }
            _ => return Ok(Outcome::None),
        }
        if prefs == store.preferences {
            return Ok(Outcome::None);
        }
        if self.page == Page::Display && self.selected < 2 {
            test.pending = Some(prefs.display);
            test.seconds = 15.;
        } else if self.page == Page::Graphics && self.selected == 0 {
            store.save_preset(prefs)?;
        } else {
            store.save(prefs)?;
        }
        Ok(Outcome::Changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture {
        path: PathBuf,
        store: settings::Store,
        audio: crate::audio::Settings,
        test: DisplayTest,
        menu: Menu,
    }

    impl Fixture {
        fn new() -> Self {
            let root = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
            let path = root.join(format!(
                "minicraft-settings-menu-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self {
                store: settings::Store::open(Ok(path.join("settings.ron"))),
                path,
                audio: Default::default(),
                test: Default::default(),
                menu: Default::default(),
            }
        }

        fn press(&mut self, action: Action) {
            let mut keys = Buttons::default();
            keys.press(action);
            self.menu
                .input(&keys, &mut self.store, &mut self.audio, &mut self.test)
                .unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn display_confirmation_and_cancel_are_transactional() {
        let mut f = Fixture::new();
        f.press(Action::Confirm);
        assert_eq!(f.menu.page, Page::Display);
        f.press(Action::Right);
        assert_eq!(f.test.pending.unwrap().mode, WindowMode::Borderless);
        assert_eq!(f.store.preferences.display.mode, WindowMode::Windowed);
        f.press(Action::Cancel);
        assert!(f.test.pending.is_none());
        assert!(!f.path.join("settings.ron").exists());
        f.press(Action::Right);
        f.press(Action::Confirm);
        assert_eq!(f.store.preferences.display.mode, WindowMode::Borderless);
        assert_eq!(
            settings::Store::open(Ok(f.path.join("settings.ron"))).preferences,
            f.store.preferences
        );
    }

    #[test]
    fn graphics_custom_and_controls_persist_independently() {
        let mut f = Fixture::new();
        f.press(Action::Down);
        f.press(Action::Confirm);
        assert_eq!(f.menu.page, Page::Graphics);
        f.press(Action::Right);
        assert_eq!(f.store.preferences.graphics.named(), Preset::Low);
        f.press(Action::Down);
        f.press(Action::Confirm);
        f.press(Action::Down);
        f.press(Action::Right);
        assert_eq!(f.store.preferences.graphics.named(), Preset::Custom);
        f.press(Action::Cancel);
        f.press(Action::Right);
        assert_eq!(f.store.preferences.graphics.named(), Preset::Low);
        f.press(Action::Cancel);
        for _ in 0..3 {
            f.press(Action::Down);
        }
        f.press(Action::Confirm);
        assert_eq!(f.menu.page, Page::Controls);
        f.press(Action::Right);
        assert_eq!(f.store.preferences.controls.movement_deadzone, 27);
        assert_eq!(
            settings::Store::open(Ok(f.path.join("settings.ron"))).preferences,
            f.store.preferences
        );
    }

    #[test]
    fn color_grading_is_adjustable_and_persisted() {
        let mut f = Fixture::new();
        f.press(Action::Down);
        f.press(Action::Confirm);
        for _ in 0..5 {
            f.press(Action::Down);
        }
        f.press(Action::Confirm);
        assert_eq!(f.menu.page, Page::Post);
        f.press(Action::Down);
        assert!(f.menu.adjustable());
        f.press(Action::Right);
        assert!(!f.store.preferences.graphics.grading);
        assert_eq!(f.store.preferences.graphics.named(), Preset::Custom);
        assert!(
            !settings::Store::open(Ok(f.path.join("settings.ron")))
                .preferences
                .graphics
                .grading
        );
    }
}
