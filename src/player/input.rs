//! Sample once, after native input and replay injection, before either gameplay pass.
use super::gameplay::Game;
use bevy::prelude::*;
use std::collections::HashMap;

pub(super) type Buttons = ButtonInput<Action>;

#[cfg(target_os = "linux")]
pub(super) fn install_receiver_fix(app: &mut App) {
    use bevy::input::gamepad::{
        RawGamepadButtonChangedEvent, RawGamepadEvent, gamepad_connection_system,
        gamepad_event_processing_system,
    };

    // Gilrs 0.11.2 lacks the Pro 3 receiver's xpad mapping. Normalize before
    // Bevy applies its trigger thresholds and tracks button edges.
    fn normalize(pads: Query<(&Gamepad, &Name)>, mut events: MessageMutator<RawGamepadEvent>) {
        use GamepadButton::{LeftTrigger2, North, RightTrigger2, West};
        for event in events.read() {
            let id = match event {
                RawGamepadEvent::Button(b) => b.gamepad,
                RawGamepadEvent::Axis(a) => a.gamepad,
                RawGamepadEvent::Connection(_) => continue,
            };
            let Ok((pad, name)) = pads.get(id) else {
                continue;
            };
            if pad.vendor_id() != Some(0x2dc8)
                || pad.product_id() != Some(0x310b)
                || name.as_str() != "8BitDo Ultimate 2 Wireless Controller"
            {
                continue;
            }
            match event {
                RawGamepadEvent::Button(b) => {
                    b.button = match b.button {
                        North => West,
                        West => North,
                        _ => continue,
                    }
                }
                RawGamepadEvent::Axis(a) => {
                    let button = match a.axis {
                        GamepadAxis::LeftZ => LeftTrigger2,
                        GamepadAxis::RightZ => RightTrigger2,
                        _ => continue,
                    };
                    *event =
                        RawGamepadButtonChangedEvent::new(id, button, (a.value + 1.) * 0.5).into();
                }
                _ => unreachable!(),
            }
        }
    }
    app.add_systems(
        PreUpdate,
        normalize
            .after(gamepad_connection_system)
            .before(gamepad_event_processing_system),
    );
}

// HUD templates use [Action] so button prompts and input share one binding.
macro_rules! bindings {
    ($($action:ident: $key:ident $label:literal $button:ident,)+) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub(crate) enum Action {
            $($action,)+ Slot(usize), Previous, Next,
        }
        const BINDINGS: &[(Action, KeyCode, GamepadButton)] = &[
            $((Action::$action, KeyCode::$key, GamepadButton::$button),)+
        ];
        pub(super) fn known_prompt(tag: &str) -> bool {
            matches!(tag, $(stringify!($action) |)+ "Move" | "Aim")
        }
        pub(super) fn prompt(tag: &str) -> (&'static str, u32) {
            use GamepadButton::*;
            let (label, button) = match tag {
                $(stringify!($action) => ($label, $button),)+
                "Move" => return ("WASD", 8),
                "Aim" => return ("ARROWS", 9),
                _ => panic!("unknown input prompt {tag}"),
            };
            // Physical button columns in gui/gamepad/atlas.json.
            let col = match button {
                South => 0, East => 1, West => 2, North => 3,
                LeftTrigger => 4, RightTrigger => 5,
                LeftTrigger2 => 6, RightTrigger2 => 7,
                LeftThumb => 10, RightThumb => 11,
                DPadUp => 13, DPadRight => 14, DPadDown => 15, DPadLeft => 16,
                Select => 17, Start => 18,
                _ => unreachable!(),
            };
            (label, col)
        }
    };
}

bindings! {
    Sprint: ShiftLeft "SHIFT" LeftTrigger2,
    Use: Space "SPACE" RightTrigger2,
    Interact: KeyR "R" South,
    Remove: KeyX "X" RightThumb,
    Travel: KeyF "F" DPadUp,
    Craft: KeyC "C" West,
    Bag: KeyE "E" North,
    Drop: KeyQ "Q" DPadDown,
    Unequip: KeyU "U" LeftThumb,
    ZoomOut: Minus "-" DPadLeft,
    ZoomIn: Equal "+" DPadRight,
    ZoomReset: Digit0 "0" Select,
    Pause: Escape "ESC" Start,
    Confirm: Enter "ENTER" South,
    Cancel: Escape "ESC" East,
    Switch: Tab "TAB" RightTrigger,
    MoveItem: KeyM "M" West,
    DropItem: KeyQ "Q" LeftTrigger2,
    Half: KeyH "H" North,
    Sort: KeyT "T" LeftTrigger,
    Single: Space "SPACE" West,
    Matching: KeyG "G" RightTrigger2,
    Deposit: KeyV "V" LeftTrigger2,
    Maximum: KeyM "M" North,
    Up: KeyW "W" DPadUp,
    Down: KeyS "S" DPadDown,
    Left: KeyA "A" DPadLeft,
    Right: KeyD "D" DPadRight,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Context {
    #[default]
    World,
    Inventory,
    Craft,
    Storage,
    Pause,
    Title,
}

impl Context {
    fn accepts(self, action: Action, gamepad: bool) -> bool {
        use Action::*;
        if matches!(self, Self::Pause | Self::Title) {
            return matches!(action, Up | Down | Left | Right | Confirm | Cancel)
                || self == Self::Pause && action == Pause;
        }
        match action {
            Pause => true,
            Bag => !gamepad || self == Self::World,
            Use | Unequip => matches!(self, Self::World | Self::Inventory),
            Half | Sort => matches!(self, Self::Inventory | Self::Storage),
            MoveItem | DropItem => self == Self::Inventory,
            Maximum => self == Self::Craft,
            Single | Matching | Deposit => self == Self::Storage,
            Switch => matches!(self, Self::Storage | Self::Craft),
            Confirm | Cancel | Up | Down | Left | Right => self != Self::World,
            _ => self == Self::World,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Device {
    #[default]
    Keyboard,
    Xbox,
    PlayStation,
}

fn family(pad: &Gamepad, name: Option<&Name>) -> Device {
    let name = name.map_or("", Name::as_str);
    if pad.vendor_id() == Some(0x054c)
        || [
            "dualsense",
            "dualshock",
            "playstation",
            "ps4",
            "ps5",
            "sony",
        ]
        .iter()
        .any(|s| {
            name.as_bytes()
                .windows(s.len())
                .any(|w| w.eq_ignore_ascii_case(s.as_bytes()))
        })
    {
        Device::PlayStation
    } else {
        Device::Xbox
    }
}

#[derive(Resource, Default)]
pub(crate) struct Controls {
    pub(super) movement: Vec2,
    pub(super) aim: IVec2,
    pub(super) device: Device,
    pub(super) paused: bool,
    pub(super) context: Context,
    menu_context: u8,
    wait_for_world_neutral: bool,
    active: Option<Entity>,
    repeat: Repeat,
}

fn stick(v: Vec2, deadzone: f32) -> Vec2 {
    let length = v.length();
    if length <= deadzone {
        Vec2::ZERO
    } else {
        v / length * ((length - deadzone) / (1. - deadzone)).min(1.)
    }
}

pub(super) fn cardinal(v: Vec2, previous: IVec2) -> IVec2 {
    if v == Vec2::ZERO {
        return IVec2::ZERO;
    }
    // Retain the previous sector near a diagonal to avoid alternating targets.
    if v.dot(previous.as_vec2()) > v.abs().max_element() * 0.85 {
        return previous;
    }
    if v.x.abs() >= v.y.abs() {
        IVec2::X * v.x.signum() as i32
    } else {
        IVec2::Y * v.y.signum() as i32
    }
}

#[derive(Default)]
struct Repeat {
    dir: IVec2,
    delay: f32,
    wait_for_center: bool,
}

impl Repeat {
    fn step(&mut self, v: Vec2, dt: f32) -> IVec2 {
        if self.wait_for_center {
            self.wait_for_center = v.length() > 0.38;
            return IVec2::ZERO;
        }
        let threshold = if self.dir == IVec2::ZERO { 0.55 } else { 0.38 };
        let dir = cardinal(stick(v, threshold), self.dir);
        if dir != self.dir {
            self.dir = dir;
            self.delay = 0.35;
            return dir;
        }
        self.delay -= dt;
        if self.delay <= 0. {
            self.delay = 0.095;
            return dir;
        }
        IVec2::ZERO
    }
}

const SLOTS: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];

const ARROWS: [KeyCode; 4] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
];
const DIRECTIONS: [IVec2; 4] = [IVec2::Y, IVec2::NEG_Y, IVec2::NEG_X, IVec2::X];

#[allow(clippy::type_complexity)]
pub(super) fn sample(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    mut sticks: Local<HashMap<Entity, [Vec2; 2]>>,
    (game, pause, app_state, menu, preferences): (
        Res<Game>,
        Option<Res<super::gameplay::pause::PauseMenu>>,
        Option<Res<State<crate::lifecycle::AppState>>>,
        Option<Res<super::gameplay::frontend::Menu>>,
        Option<Res<crate::settings::Store>>,
    ),
    (time, mut clock, mut next): (
        Res<Time<Real>>,
        ResMut<Time<Virtual>>,
        Option<ResMut<NextState<crate::lifecycle::AppState>>>,
    ),
    (mut state, mut buttons): (ResMut<Controls>, ResMut<Buttons>),
    #[cfg(feature = "debug-tools")] egui: Res<bevy_egui::input::EguiWantsInput>,
) {
    use Action::*;
    use GamepadButton as Pad;
    use KeyCode as Key;
    let preferences = preferences
        .as_ref()
        .map_or_else(crate::settings::Controls::default, |s| {
            s.preferences.controls
        });
    let movement_deadzone = f32::from(preferences.movement_deadzone) / 100.;
    let aim_deadzone = f32::from(preferences.aim_deadzone) / 100.;
    buttons.clear();
    let context = if app_state.as_ref().is_some_and(|app| {
        matches!(
            app.get(),
            crate::lifecycle::AppState::Title | crate::lifecycle::AppState::Loading
        )
    }) {
        Context::Title
    } else if state.paused {
        Context::Pause
    } else {
        game.context()
    };
    let menu_context = match context {
        Context::Title => menu.as_ref().map_or(0, |menu| menu.input_context()),
        Context::Pause => pause.as_ref().map_or(0, |pause| {
            if pause.settings {
                16 + pause.settings_context()
            } else {
                2 * u8::from(pause.help) + 4 * u8::from(pause.error_visible)
            }
        }),
        _ => 0,
    };
    let previous_context = state.context;
    let changed = previous_context != context || state.menu_context != menu_context;
    if context == Context::World && previous_context != Context::World {
        state.wait_for_world_neutral = true;
    }
    state.context = context;
    state.menu_context = menu_context;
    let old = state.active;
    sticks.retain(|id, _| pads.contains(*id));
    let mut choice = None;
    for (id, pad, _) in &pads {
        let last = sticks.entry(id).or_default();
        let mut moved = false;
        for (prev, (axis, deadzone)) in last.iter_mut().zip([
            (pad.left_stick(), movement_deadzone),
            (pad.right_stick(), aim_deadzone),
        ]) {
            if axis.length() <= deadzone {
                *prev = Vec2::ZERO;
            } else if prev.distance(axis) > 0.22 {
                moved = true;
                *prev = axis;
            }
        }
        let pressed = pad
            .get_just_pressed()
            .any(|button| BINDINGS.iter().any(|b| b.2 == *button));
        if pressed || moved {
            choice = choice.max(Some((pressed, Some(id) == old, id)));
        }
    }
    let keyboard = keys.get_just_pressed().any(|key| {
        ARROWS.contains(key) || SLOTS.contains(key) || BINDINGS.iter().any(|b| b.1 == *key)
    });
    state.active = if keyboard {
        None
    } else {
        choice
            .map(|c| c.2)
            .or_else(|| old.filter(|id| pads.contains(*id)))
    };
    let pad = state.active.and_then(|id| pads.get(id).ok());
    if old != state.active {
        state.aim = IVec2::ZERO;
    }
    state.device = pad.map_or(Device::Keyboard, |(_, p, name)| match preferences.glyphs {
        crate::settings::Glyphs::Automatic => family(p, name),
        crate::settings::Glyphs::Xbox => Device::Xbox,
        crate::settings::Glyphs::PlayStation => Device::PlayStation,
    });
    if changed || old != state.active {
        state.repeat = default();
        // Walking into a menu must not move the selection until the stick returns.
        state.repeat.wait_for_center = changed
            && (state.movement.length() >= 0.55
                || pad.as_ref().is_some_and(|(_, pad, _)| {
                    [Pad::DPadUp, Pad::DPadDown, Pad::DPadLeft, Pad::DPadRight]
                        .into_iter()
                        .any(|button| pad.pressed(button))
                }));
        buttons.release_all();
    }
    let pad = pad.map(|(_, p, _)| p);
    #[cfg(feature = "debug-tools")]
    if egui.wants_any_keyboard_input() {
        buttons.release_all();
        return;
    }
    let world = context == Context::World;
    let navigate = if context != Context::World
        && let Some(p) = pad
    {
        let dpad = Vec2::new(
            f32::from(p.pressed(Pad::DPadRight)) - f32::from(p.pressed(Pad::DPadLeft)),
            f32::from(p.pressed(Pad::DPadUp)) - f32::from(p.pressed(Pad::DPadDown)),
        );
        state.repeat.step(
            if dpad == Vec2::ZERO {
                p.left_stick()
            } else {
                dpad
            },
            time.delta_secs(),
        )
    } else {
        IVec2::ZERO
    };
    for &(action, key, button) in BINDINGS {
        if !context.accepts(action, pad.is_some()) {
            continue;
        }
        let mut edge = pad.map_or_else(|| keys.just_pressed(key), |p| p.just_pressed(button));
        match action {
            Up | Down | Left | Right => {
                let i = match action {
                    Up => 0,
                    Down => 1,
                    Left => 2,
                    _ => 3,
                };
                edge |= if pad.is_some() {
                    navigate == DIRECTIONS[i]
                } else {
                    keys.just_pressed(ARROWS[i])
                };
            }
            Pause if !world && pad.is_none() => edge = state.paused && edge,
            Bag if pad.is_none() => {
                edge |= match context {
                    Context::Inventory | Context::World => keys.just_pressed(Key::Tab),
                    _ => keys.any_just_pressed([Key::KeyR, Key::KeyC]),
                }
            }
            _ => {}
        }
        // Only a real down edge can start a hold, even across menu transitions.
        let held = pad.map_or_else(|| keys.pressed(key), |p| p.pressed(button));
        if edge {
            buttons.reset(action);
            buttons.press(action);
        } else if held && action == Sprint {
            buttons.press(action);
        }
        if !held {
            buttons.release(action);
        }
    }
    for (i, key) in SLOTS.into_iter().enumerate() {
        buttons.reset(Slot(i));
        if context != Context::Title && pad.is_none() && keys.just_pressed(key) {
            buttons.press(Slot(i));
        }
    }
    for (action, button) in [(Previous, Pad::LeftTrigger), (Next, Pad::RightTrigger)] {
        buttons.reset(action);
        if world && pad.is_some_and(|p| p.just_pressed(button)) {
            buttons.press(action);
        }
    }
    if buttons.just_pressed(Pause)
        && !pause
            .as_ref()
            .is_some_and(|pause| pause.settings || pause.help || pause.error_visible)
        && (state.paused || (game.enabled && !clock.is_paused()))
    {
        state.paused = !state.paused;
        if state.paused {
            clock.pause();
        } else {
            clock.unpause();
        }
        if let Some(next) = &mut next {
            next.set(if state.paused {
                crate::lifecycle::AppState::Pause
            } else {
                crate::lifecycle::AppState::Gameplay
            });
        }
        buttons.reset_all();
    }
    if let Some(p) = pad {
        state.movement = stick(p.left_stick(), movement_deadzone);
        state.aim = cardinal(stick(p.right_stick(), aim_deadzone), state.aim);
    } else {
        let down = |key| f32::from(keys.pressed(key));
        state.movement = Vec2::new(
            down(Key::KeyD) - down(Key::KeyA),
            down(Key::KeyW) - down(Key::KeyS),
        );
        state.aim = ARROWS
            .into_iter()
            .zip(DIRECTIONS)
            .rev()
            .find_map(|(key, dir)| keys.pressed(key).then_some(dir))
            .unwrap_or_default();
    }
    if state.wait_for_world_neutral {
        let sprint = pad.map_or_else(
            || keys.pressed(Key::ShiftLeft),
            |p| p.pressed(Pad::LeftTrigger2),
        );
        if state.movement == Vec2::ZERO && state.aim == IVec2::ZERO && !sprint {
            state.wait_for_world_neutral = false;
        } else {
            state.movement = Vec2::ZERO;
            state.aim = IVec2::ZERO;
            buttons.reset(Sprint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GamepadButton as Pad;
    use bevy::input::{
        InputPlugin,
        gamepad::{
            GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
            RawGamepadButtonChangedEvent, RawGamepadEvent,
        },
    };

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .init_resource::<Game>()
            .init_resource::<Time<Real>>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<Controls>()
            .init_resource::<Buttons>()
            .add_systems(Update, sample);
        #[cfg(feature = "debug-tools")]
        app.init_resource::<bevy_egui::input::EguiWantsInput>();
        #[cfg(target_os = "linux")]
        install_receiver_fix(&mut app);
        app
    }

    fn connect(app: &mut App, id: Entity, vendor_id: Option<u16>) {
        app.world_mut().write_message(GamepadConnectionEvent::new(
            id,
            GamepadConnection::Connected {
                name: "Wireless Controller".into(),
                vendor_id,
                product_id: None,
            },
        ));
        app.update();
    }

    fn button(app: &mut App, id: Entity, button: Pad, value: f32) {
        app.world_mut()
            .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
                id, button, value,
            )));
    }

    fn axis(app: &mut App, id: Entity, axis: GamepadAxis, value: f32) {
        app.world_mut()
            .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
                id, axis, value,
            )));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn pro3_receiver_maps_xpad_buttons_and_signed_triggers() {
        let mut app = app();
        let id = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(GamepadConnectionEvent::new(
            id,
            GamepadConnection::Connected {
                name: "8BitDo Ultimate 2 Wireless Controller".into(),
                vendor_id: Some(0x2dc8),
                product_id: Some(0x310b),
            },
        ));
        button(&mut app, id, Pad::North, 1.);
        app.update();
        let actions = app.world().resource::<Buttons>();
        assert!(actions.just_pressed(Action::Craft));
        assert!(!actions.just_pressed(Action::Remove));
        button(&mut app, id, Pad::North, 0.);
        button(&mut app, id, Pad::West, 1.);
        app.update();
        let actions = app.world().resource::<Buttons>();
        assert!(actions.just_pressed(Action::Bag));
        assert!(actions.just_released(Action::Craft));
        for (axis_id, action) in [
            (GamepadAxis::LeftZ, Action::Sprint),
            (GamepadAxis::RightZ, Action::Use),
        ] {
            axis(&mut app, id, axis_id, -1.);
            app.update();
            assert!(!app.world().resource::<Buttons>().pressed(action));
            axis(&mut app, id, axis_id, 0.6);
            app.update();
            assert!(app.world().resource::<Buttons>().just_pressed(action));
            axis(&mut app, id, axis_id, 1.);
            app.update();
            let actions = app.world().resource::<Buttons>();
            assert!(actions.pressed(action) && !actions.just_pressed(action));
            axis(&mut app, id, axis_id, -1.);
            app.update();
            assert!(app.world().resource::<Buttons>().just_released(action));
        }
        let other = app.world_mut().spawn_empty().id();
        connect(&mut app, other, Some(0x2dc8));
        button(&mut app, other, Pad::West, 1.);
        app.update();
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Craft)
        );
    }

    #[test]
    fn drift_dual_sticks_triggers_and_reconnection() {
        let mut app = app();
        let sony = app.world_mut().spawn_empty().id();
        let other = app.world_mut().spawn_empty().id();
        connect(&mut app, sony, Some(0x054c));
        connect(&mut app, other, None);
        axis(&mut app, sony, GamepadAxis::LeftStickX, 0.15);
        axis(&mut app, sony, GamepadAxis::RightStickY, 0.24);
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Keyboard);
        axis(&mut app, sony, GamepadAxis::LeftStickX, 1.);
        axis(&mut app, sony, GamepadAxis::LeftStickY, -1.);
        axis(&mut app, sony, GamepadAxis::RightStickY, 1.);
        button(&mut app, sony, Pad::LeftTrigger2, 0.95);
        button(&mut app, sony, Pad::RightTrigger2, 1.);
        app.update();
        let state = app.world().resource::<Controls>();
        assert_eq!(state.device, Device::PlayStation);
        assert!(
            state
                .movement
                .abs_diff_eq(Vec2::new(1., -1.).normalize(), 0.001)
        );
        assert_eq!(state.aim, IVec2::Y);
        let actions = app.world().resource::<Buttons>();
        assert!(actions.just_pressed(Action::Use) && actions.pressed(Action::Sprint));
        app.update();
        let actions = app.world().resource::<Buttons>();
        assert!(actions.pressed(Action::Use) && !actions.just_pressed(Action::Use));
        axis(&mut app, sony, GamepadAxis::RightStickY, 0.);
        button(&mut app, sony, Pad::RightTrigger2, 0.);
        app.update();
        assert!(app.world().resource::<Buttons>().just_released(Action::Use));
        assert_eq!(app.world().resource::<Controls>().aim, IVec2::ZERO);
        button(&mut app, other, Pad::DPadUp, 1.);
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Xbox);
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Travel)
        );
        assert_eq!(app.world().resource::<Controls>().movement, Vec2::ZERO);
        app.world_mut().write_message(GamepadConnectionEvent::new(
            other,
            GamepadConnection::Disconnected,
        ));
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Keyboard);
        connect(&mut app, other, Some(0x054c));
        button(&mut app, other, Pad::South, 1.);
        app.update();
        assert_eq!(
            app.world().resource::<Controls>().device,
            Device::PlayStation
        );
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Interact)
        );
    }

    #[test]
    fn player_deadzones_and_glyph_override_affect_active_controller() {
        let mut app = app();
        let mut store = crate::settings::Store::open(Err("test only".into()));
        store.preferences.controls.movement_deadzone = 50;
        store.preferences.controls.aim_deadzone = 60;
        store.preferences.controls.glyphs = crate::settings::Glyphs::PlayStation;
        app.insert_resource(store);
        let id = app.world_mut().spawn_empty().id();
        connect(&mut app, id, None);
        button(&mut app, id, Pad::South, 1.);
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.4);
        axis(&mut app, id, GamepadAxis::RightStickX, 0.5);
        app.update();
        let controls = app.world().resource::<Controls>();
        assert_eq!(controls.device, Device::PlayStation);
        assert_eq!(controls.movement, Vec2::ZERO);
        assert_eq!(controls.aim, IVec2::ZERO);
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.9);
        axis(&mut app, id, GamepadAxis::RightStickX, 0.9);
        app.update();
        let controls = app.world().resource::<Controls>();
        assert!(controls.movement.x > 0.);
        assert_eq!(controls.aim, IVec2::X);
        app.world_mut()
            .resource_mut::<crate::settings::Store>()
            .preferences
            .controls
            .glyphs = crate::settings::Glyphs::Xbox;
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Xbox);
    }

    #[test]
    fn active_stick_does_not_reclaim_keyboard_or_change_menu_selection() {
        let mut app = app();
        let id = app.world_mut().spawn_empty().id();
        connect(&mut app, id, None);
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.9);
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Xbox);
        // Simulate the existing PreUpdate keyboard replay immediately after Bevy's input pass.
        app.add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u32>| {
                *frame += 1;
                keys.reset_all();
                match *frame {
                    1 => {
                        keys.press(KeyCode::KeyW);
                        keys.press(KeyCode::ArrowLeft);
                        keys.press(KeyCode::ShiftLeft);
                        keys.press(KeyCode::Space);
                    }
                    2 => keys.press(KeyCode::Tab),
                    3 => keys.press(KeyCode::ArrowDown),
                    _ => (),
                }
            })
            .after(bevy::input::InputSystems),
        );
        button(&mut app, id, Pad::West, 1.);
        app.update();
        let state = app.world().resource::<Controls>();
        assert_eq!(state.device, Device::Keyboard);
        assert_eq!(state.movement, Vec2::Y);
        assert_eq!(state.aim, IVec2::NEG_X);
        let actions = app.world().resource::<Buttons>();
        assert!(actions.pressed(Action::Sprint) && actions.just_pressed(Action::Use));
        assert!(!actions.just_pressed(Action::Craft));
        app.update();
        assert!(app.world().resource::<Buttons>().just_pressed(Action::Bag));
        app.world_mut().resource_mut::<Game>().bag.open = true;
        app.update();
        assert!(app.world().resource::<Buttons>().just_pressed(Action::Down));
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.89);
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Keyboard);
        assert!(
            !app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Right)
        );
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.);
        button(&mut app, id, Pad::South, 1.);
        app.update();
        let actions = app.world().resource::<Buttons>();
        assert!(actions.just_pressed(Action::Confirm));
        assert!(!actions.just_pressed(Action::Interact));
    }

    #[test]
    fn menu_and_pause_consume_holds_until_released() {
        let mut app = app();
        let id = app.world_mut().spawn_empty().id();
        connect(&mut app, id, None);
        axis(&mut app, id, GamepadAxis::LeftStickX, 1.);
        button(&mut app, id, Pad::North, 1.);
        app.update();
        app.world_mut().resource_mut::<Game>().bag.open = true;
        app.update();
        assert!(
            !app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Right)
        );
        axis(&mut app, id, GamepadAxis::LeftStickX, 0.);
        app.update();
        axis(&mut app, id, GamepadAxis::LeftStickX, 1.);
        app.update();
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Right)
        );
        button(&mut app, id, Pad::East, 1.);
        button(&mut app, id, Pad::RightTrigger2, 1.);
        app.update();
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Cancel)
        );
        app.world_mut().resource_mut::<Game>().bag.open = false;
        app.update();
        assert!(!app.world().resource::<Buttons>().pressed(Action::Use));
        button(&mut app, id, Pad::Start, 1.);
        app.update();
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        button(&mut app, id, Pad::Start, 0.);
        button(&mut app, id, Pad::RightTrigger2, 0.);
        app.update();
        button(&mut app, id, Pad::Start, 1.);
        button(&mut app, id, Pad::RightTrigger2, 1.);
        app.update();
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        app.update();
        assert!(!app.world().resource::<Buttons>().pressed(Action::Use));
    }

    #[test]
    fn settings_cancel_does_not_resume_and_gamepad_can_adjust() {
        let mut app = app();
        let mut pause = super::super::gameplay::pause::PauseMenu::default();
        pause.settings = true;
        app.insert_resource(pause);
        app.world_mut().resource_mut::<Controls>().paused = true;
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u8>| {
                *frame += 1;
                if *frame == 1 {
                    keys.press(KeyCode::Escape);
                }
            })
            .after(bevy::input::InputSystems),
        );
        app.update();
        assert!(app.world().resource::<Controls>().paused);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Cancel)
        );
        let id = app.world_mut().spawn_empty().id();
        connect(&mut app, id, None);
        button(&mut app, id, Pad::DPadRight, 1.);
        app.update();
        assert_eq!(app.world().resource::<Controls>().device, Device::Xbox);
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Right)
        );
        assert!(app.world().resource::<Controls>().paused);
    }

    #[test]
    fn held_dpad_does_not_repeat_into_nested_pause_menu() {
        let mut app = app();
        app.init_resource::<super::super::gameplay::pause::PauseMenu>();
        app.world_mut().resource_mut::<Controls>().paused = true;
        let id = app.world_mut().spawn_empty().id();
        connect(&mut app, id, None);
        button(&mut app, id, Pad::DPadDown, 1.);
        app.update();
        assert!(app.world().resource::<Buttons>().just_pressed(Action::Down));
        app.world_mut()
            .resource_mut::<super::super::gameplay::pause::PauseMenu>()
            .settings = true;
        app.update();
        assert!(!app.world().resource::<Buttons>().just_pressed(Action::Down));
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_secs(1));
        app.update();
        assert!(!app.world().resource::<Buttons>().just_pressed(Action::Down));
        button(&mut app, id, Pad::DPadDown, 0.);
        app.update();
        button(&mut app, id, Pad::DPadDown, 1.);
        app.update();
        assert!(app.world().resource::<Buttons>().just_pressed(Action::Down));
    }

    #[test]
    fn numeric_slots_remain_available_in_inventory() {
        let mut app = app();
        app.world_mut().resource_mut::<Game>().bag.open = true;
        app.add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u8>| {
                *frame += 1;
                if *frame == 1 {
                    keys.press(KeyCode::Digit3);
                }
            })
            .after(bevy::input::InputSystems),
        );
        app.update();
        assert!(
            app.world()
                .resource::<Buttons>()
                .just_pressed(Action::Slot(2))
        );
    }

    #[test]
    fn title_context_never_emits_gameplay_actions() {
        let mut app = app();
        app.insert_resource(State::new(crate::lifecycle::AppState::Title));
        app.add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u8>| {
                *frame += 1;
                if *frame == 1 {
                    keys.press(KeyCode::Space);
                    keys.press(KeyCode::Digit1);
                    keys.press(KeyCode::Escape);
                }
            })
            .after(bevy::input::InputSystems),
        );
        app.update();
        let buttons = app.world().resource::<Buttons>();
        assert!(!buttons.pressed(Action::Use));
        assert!(!buttons.pressed(Action::Slot(0)));
        assert!(buttons.just_pressed(Action::Cancel));
        assert!(!app.world().resource::<Controls>().paused);
    }

    #[test]
    fn held_movement_and_sprint_wait_for_neutral_after_menu() {
        let mut app = app();
        app.insert_resource(State::new(crate::lifecycle::AppState::Title));
        app.add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u8>| {
                *frame += 1;
                match *frame {
                    1 | 4 => {
                        keys.press(KeyCode::KeyW);
                        keys.press(KeyCode::ShiftLeft);
                    }
                    3 => {
                        keys.release(KeyCode::KeyW);
                        keys.release(KeyCode::ShiftLeft);
                    }
                    _ => {}
                }
            })
            .after(bevy::input::InputSystems),
        );
        app.update();
        app.insert_resource(State::new(crate::lifecycle::AppState::Gameplay));
        app.update();
        assert_eq!(app.world().resource::<Controls>().movement, Vec2::ZERO);
        assert!(!app.world().resource::<Buttons>().pressed(Action::Sprint));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Controls>().movement, Vec2::Y);
        assert!(app.world().resource::<Buttons>().pressed(Action::Sprint));
    }

    #[test]
    fn menu_repeat_and_cardinal_hysteresis() {
        let mut repeat = Repeat::default();
        assert_eq!(repeat.step(Vec2::X * 0.49, 0.01), IVec2::ZERO);
        assert_eq!(repeat.step(Vec2::X, 0.01), IVec2::X);
        assert_eq!(repeat.step(Vec2::X, 0.3), IVec2::ZERO);
        assert_eq!(repeat.step(Vec2::X, 0.06), IVec2::X);
        assert_eq!(repeat.step(Vec2::X, 0.1), IVec2::X);
        assert_eq!(repeat.step(Vec2::Y, 0.01), IVec2::Y);
        assert_eq!(repeat.step(Vec2::ZERO, 0.1), IVec2::ZERO);
        assert_eq!(repeat.step(Vec2::Y, 0.01), IVec2::Y);
        assert_eq!(cardinal(Vec2::new(0.95, 1.), IVec2::X), IVec2::X);
        assert_eq!(cardinal(Vec2::new(0.7, 1.), IVec2::X), IVec2::Y);
        assert!((stick(Vec2::X * 0.61, 0.22).length() - 0.5).abs() < 0.001);
    }

    #[test]
    fn bindings_are_unambiguous_in_each_context() {
        for context in [
            Context::World,
            Context::Inventory,
            Context::Craft,
            Context::Storage,
            Context::Pause,
        ] {
            for &(action, key, button) in BINDINGS {
                for &(other, other_key, other_button) in BINDINGS {
                    if other == action {
                        continue;
                    }
                    if context.accepts(action, true) && context.accepts(other, true) {
                        assert_ne!(button, other_button, "{context:?}: {action:?}, {other:?}");
                    }
                    if context.accepts(action, false)
                        && context.accepts(other, false)
                        && ![action, other].contains(&Action::Pause)
                    {
                        assert_ne!(key, other_key, "{context:?}: {action:?}, {other:?}");
                    }
                }
            }
        }
    }
}
