//! What the menus call the controls and the bindings. The gamepad's buttons are named as
//! on the PlayStation 2's pad, whose layout the defaults follow; the keys as the player's
//! keyboard layout has them, learned as they're pressed and guessed for the rest
//! ([`KeyNames`]).

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};
use rac_input::{Action, Binding, Control, Device, InputSettings, MoveKey, WheelDirection};
use serde::{Deserialize, de::IntoDeserializer};
use std::collections::BTreeMap;

use crate::settings::{self, Paths};

/// What the keyboard's layout calls its keys (`KeyCode` is the key's place): an AZERTY
/// keyboard's `KeyW` is its Z. The platforms have no common way to ask the layout, so
/// each key's name is learned as it is pressed, and saved (`key_names` in
/// `settings.toml`) to be right from the next start. The keys not pressed yet are named
/// as every layout in [`LAYOUTS`] that agrees with the names learned so far names them,
/// so the first press of W on an AZERTY keyboard names the rest of it.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct KeyNames {
    /// What each key pressed typed, US names included: a W typed by `KeyW` rules
    /// AZERTY out.
    learned: BTreeMap<KeyCode, String>,
    /// What the layouts that agree with `learned` all call the keys it lacks, where
    /// that isn't the US name.
    guessed: BTreeMap<KeyCode, String>,
}

impl KeyNames {
    /// The names saved, by their keys' `KeyCode` names; any the build doesn't know are
    /// left out.
    pub fn from_saved(saved: &BTreeMap<String, String>) -> Self {
        let learned = saved
            .iter()
            .filter_map(|(code, name)| {
                let deserializer: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
                    code.as_str().into_deserializer();
                Some((KeyCode::deserialize(deserializer).ok()?, name.clone()))
            })
            .collect();
        Self::from_learned(learned)
    }

    fn from_learned(learned: BTreeMap<KeyCode, String>) -> Self {
        let guessed = guess(&learned);
        Self { learned, guessed }
    }

    pub fn to_saved(&self) -> BTreeMap<String, String> {
        self.learned
            .iter()
            .map(|(code, name)| (format!("{code:?}"), name.clone()))
            .collect()
    }

    /// Notes that `key` typed `typed`; whether its name was new.
    pub fn learn(&mut self, key: KeyCode, typed: &Key) -> bool {
        let Some(name) = typed_name(key, typed) else {
            return false;
        };
        if self.learned.get(&key) == Some(&name) {
            return false;
        }
        self.learned.insert(key, name);
        self.guessed = guess(&self.learned);
        true
    }

    fn name(&self, key: KeyCode) -> Option<&str> {
        self.learned
            .get(&key)
            .or_else(|| self.guessed.get(&key))
            .map(String::as_str)
    }
}

/// The places [`LAYOUTS`] name, row by row: the signs left of 1 and right of 0, then
/// the top, home and bottom rows.
const PLACES: [KeyCode; 38] = {
    use KeyCode::*;
    [
        Backquote,
        Minus,
        Equal,
        KeyQ,
        KeyW,
        KeyE,
        KeyR,
        KeyT,
        KeyY,
        KeyU,
        KeyI,
        KeyO,
        KeyP,
        BracketLeft,
        BracketRight,
        Backslash,
        KeyA,
        KeyS,
        KeyD,
        KeyF,
        KeyG,
        KeyH,
        KeyJ,
        KeyK,
        KeyL,
        Semicolon,
        Quote,
        IntlBackslash,
        KeyZ,
        KeyX,
        KeyC,
        KeyV,
        KeyB,
        KeyN,
        KeyM,
        Comma,
        Period,
        Slash,
    ]
};

/// In a layout, a key with no name to go by: a dead key, one the layout's keyboards
/// lack, or one its variants disagree on. It neither rules the layout out nor names
/// the key.
const UNNAMED: char = '_';

/// Common layouts, as what each of [`PLACES`] types unshifted (spaces part the rows).
/// The guess goes only as far as the layouts agree, so one missing here costs only
/// guesses, unless the keys pressed match a listed layout that differs elsewhere.
const LAYOUTS: &[&str] = &[
    "`-= qwertyuiop[]\\ asdfghjkl;' _zxcvbnm,./", // US
    "`-= qwertyuiop[]# asdfghjkl;' \\zxcvbnm,./", // UK
    "²)= azertyuiop_$* qsdfghjklmù <wxcvbn,;:!",  // French
    "²)- azertyuiop_$µ qsdfghjklmù <wxcvbn,;:=",  // Belgian
    "_ß_ qwertzuiopü+# asdfghjklöä <yxcvbnm,.-",  // German
    "§'_ qwertzuiopü_$ asdfghjklöä <yxcvbnm,.-",  // Swiss German
    "§'_ qwertzuiopè_$ asdfghjkléà <yxcvbnm,.-",  // Swiss French
    "º'¡ qwertyuiop_+ç asdfghjklñ_ <zxcvbnm,.-",  // Spanish
    "\\'ì qwertyuiopè+ù asdfghjklòà <zxcvbnm,.-", // Italian
    "\\'« qwertyuiop+__ asdfghjklçº <zxcvbnm,.-", // Portuguese
    "§+_ qwertyuiopå_' asdfghjklöä <zxcvbnm,.-",  // Swedish and Finnish
    "|+\\ qwertyuiopå_' asdfghjkløæ <zxcvbnm,.-", // Norwegian
    "½+_ qwertyuiopå_' asdfghjklæø <zxcvbnm,.-",  // Danish
    "`[] ',.pyfgcrl/=\\ aoeuidhtns- _;qjkxbmwvz", // Dvorak
    "`-= qwfpgjluy;[]\\ arstdhneio' _zxcvbkm,./", // Colemak
];

/// A layout's names for [`PLACES`], as a press would name them.
fn layout_names(layout: &str) -> Vec<Option<String>> {
    layout
        .chars()
        .filter(|sign| *sign != ' ')
        .map(|sign| (sign != UNNAMED).then(|| sign_name(sign)).flatten())
        .collect()
}

/// The names the layouts that agree with `learned` all give the keys it lacks. While
/// the US layout agrees, they're all the US names, so nothing is guessed before a press
/// rules it out.
fn guess(learned: &BTreeMap<KeyCode, String>) -> BTreeMap<KeyCode, String> {
    let agreeing: Vec<_> = LAYOUTS
        .iter()
        .map(|layout| layout_names(layout))
        .filter(|names| {
            PLACES
                .iter()
                .zip(names)
                .all(|(key, name)| match (learned.get(key), name) {
                    (Some(learned), Some(name)) => learned == name,
                    _ => true,
                })
        })
        .collect();
    let mut guessed = BTreeMap::new();
    let Some((first, rest)) = agreeing.split_first() else {
        return guessed;
    };
    for (index, &key) in PLACES.iter().enumerate() {
        if learned.contains_key(&key) {
            continue;
        }
        let Some(name) = &first[index] else {
            continue;
        };
        if rest.iter().all(|names| names[index].as_ref() == Some(name)) && *name != place_name(key)
        {
            guessed.insert(key, name.clone());
        }
    }
    guessed
}

/// The keys that type a letter or a sign, which layouts move about. The digits are left
/// with their own names: an AZERTY keyboard's 1 types & but has 1 on it too.
fn types_a_sign(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        key,
        KeyA | KeyB
            | KeyC
            | KeyD
            | KeyE
            | KeyF
            | KeyG
            | KeyH
            | KeyI
            | KeyJ
            | KeyK
            | KeyL
            | KeyM
            | KeyN
            | KeyO
            | KeyP
            | KeyQ
            | KeyR
            | KeyS
            | KeyT
            | KeyU
            | KeyV
            | KeyW
            | KeyX
            | KeyY
            | KeyZ
            | Backquote
            | Minus
            | Equal
            | BracketLeft
            | BracketRight
            | Backslash
            | Semicolon
            | Quote
            | Comma
            | Period
            | Slash
            | IntlBackslash
            | IntlRo
            | IntlYen
    )
}

/// What a press of `key` that typed `typed` names it: the sign, a letter in capitals.
fn typed_name(key: KeyCode, typed: &Key) -> Option<String> {
    if !types_a_sign(key) {
        return None;
    }
    let Key::Character(text) = typed else {
        return None;
    };
    let mut chars = text.chars();
    let (Some(sign), None) = (chars.next(), chars.next()) else {
        return None;
    };
    sign_name(sign)
}

/// A sign's name: itself, a letter in capitals.
fn sign_name(sign: char) -> Option<String> {
    if sign.is_control() || sign.is_whitespace() {
        return None;
    }
    // A capital only where it is the same letter: not ß's SS, nor the micro sign's
    // Greek capital mu, which reads as an M.
    let capital: String = sign.to_uppercase().collect();
    Some(if capital.to_lowercase() == sign.to_string() {
        capital
    } else {
        sign.into()
    })
}

/// Learns the names of the keys pressed without a modifier, which would change what they
/// type, and saves them when one changes.
pub fn learn_key_names(
    mut presses: MessageReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    mut names: ResMut<KeyNames>,
    paths: Option<Res<Paths>>,
) {
    let modified = keys.any_pressed([
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    let mut changed = false;
    for press in presses.read() {
        if press.state == ButtonState::Pressed && !press.repeat && !modified {
            changed |= names
                .bypass_change_detection()
                .learn(press.key_code, &press.logical_key);
        }
    }
    if !changed {
        return;
    }
    names.set_changed();
    if let Some(paths) = paths {
        let saved = names.to_saved();
        if let Err(error) = settings::update(&paths.settings_file, |settings| {
            settings.key_names = saved;
        }) {
            warn!("could not save the keys' names: {error:#}");
        }
    }
}

pub fn control(control: Control) -> &'static str {
    match control {
        Control::Move(MoveKey::Forward) => "Move forward",
        Control::Move(MoveKey::Back) => "Move back",
        Control::Move(MoveKey::Left) => "Move left",
        Control::Move(MoveKey::Right) => "Move right",
        Control::Action(action) => self::action(action),
    }
}

pub fn action(action: Action) -> &'static str {
    match action {
        Action::Jump => "Jump",
        Action::Crouch => "Crouch",
        Action::Melee => "Wrench",
        Action::Fire => "Fire",
        Action::QuickSelect => "Quick select",
        Action::Strafe => "Strafe",
        Action::LockOn => "Lock on",
        Action::FirstPerson => "Look round",
        Action::NextWeapon => "Next gun",
        Action::PrevWeapon => "Previous gun",
        Action::Map => "Map",
        Action::Pause => "Pause",
        Action::UiUp => "Menu up",
        Action::UiDown => "Menu down",
        Action::UiLeft => "Menu left",
        Action::UiRight => "Menu right",
        Action::UiAccept => "Menu choose",
        Action::UiBack => "Menu back",
        Action::UiClear => "Clear a binding",
    }
}

/// A binding's name, in lower case where it isn't a name of its own ("left mouse",
/// "d-pad up"), for running text; [`capitalised`] makes a label of it.
pub fn binding(binding: Binding, keys: &KeyNames) -> String {
    match binding {
        Binding::Key(key) => self::key(key, keys),
        Binding::Mouse(button) => mouse(button),
        Binding::Pad(button) => pad(button),
        Binding::PadBoth(a, b) => format!("{} + {}", pad(a), pad(b)),
        Binding::Wheel(WheelDirection::Up) => "wheel up".into(),
        Binding::Wheel(WheelDirection::Down) => "wheel down".into(),
    }
}

pub fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A control's bindings for running text: the keyboard and mouse's, then the gamepad's,
/// as "right mouse / L2 or R2".
pub fn bindings_of(settings: &InputSettings, keys: &KeyNames, control: Control) -> String {
    let on = |device| {
        let names: Vec<_> = (0..control.slots(device))
            .filter_map(|index| {
                settings.binding_in(rac_input::Slot {
                    control,
                    device,
                    index,
                })
            })
            .map(|binding| self::binding(binding, keys))
            .collect();
        names.join(" or ")
    };
    let sides: Vec<_> = [on(Device::KeyboardMouse), on(Device::Gamepad)]
        .into_iter()
        .filter(|side| !side.is_empty())
        .collect();
    if sides.is_empty() {
        "unbound".into()
    } else {
        sides.join(" / ")
    }
}

fn key(key: KeyCode, keys: &KeyNames) -> String {
    keys.name(key)
        .map(str::to_owned)
        .unwrap_or_else(|| place_name(key))
}

/// What a US keyboard calls the key in `key`'s place.
fn place_name(key: KeyCode) -> String {
    let named = match key {
        KeyCode::Space => "Space",
        KeyCode::Enter => "Enter",
        KeyCode::Escape => "Esc",
        KeyCode::Backspace => "Backspace",
        KeyCode::Tab => "Tab",
        KeyCode::Delete => "Delete",
        KeyCode::Insert => "Insert",
        KeyCode::Home => "Home",
        KeyCode::End => "End",
        KeyCode::PageUp => "Page up",
        KeyCode::PageDown => "Page down",
        KeyCode::CapsLock => "Caps lock",
        KeyCode::ShiftLeft => "Left Shift",
        KeyCode::ShiftRight => "Right Shift",
        KeyCode::ControlLeft => "Left Ctrl",
        KeyCode::ControlRight => "Right Ctrl",
        KeyCode::AltLeft => "Left Alt",
        KeyCode::AltRight => "Right Alt",
        KeyCode::SuperLeft => "Left Super",
        KeyCode::SuperRight => "Right Super",
        KeyCode::ArrowUp => "Up",
        KeyCode::ArrowDown => "Down",
        KeyCode::ArrowLeft => "Left",
        KeyCode::ArrowRight => "Right",
        KeyCode::Backquote => "`",
        KeyCode::Minus => "-",
        KeyCode::Equal => "=",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Backslash => "\\",
        KeyCode::Semicolon => ";",
        KeyCode::Quote => "'",
        KeyCode::Comma => ",",
        KeyCode::Period => ".",
        KeyCode::Slash => "/",
        KeyCode::NumpadEnter => "Num Enter",
        KeyCode::NumpadAdd => "Num +",
        KeyCode::NumpadSubtract => "Num -",
        KeyCode::NumpadMultiply => "Num *",
        KeyCode::NumpadDivide => "Num /",
        KeyCode::NumpadDecimal => "Num .",
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    // The rest by their codes' names: `KeyW` is W, `Digit1` is 1, `Numpad1` Num 1, `F5` F5.
    let code = format!("{key:?}");
    if let Some(letter) = code.strip_prefix("Key") {
        letter.into()
    } else if let Some(digit) = code.strip_prefix("Digit") {
        digit.into()
    } else if let Some(digit) = code.strip_prefix("Numpad") {
        format!("Num {digit}")
    } else {
        code
    }
}

fn mouse(button: MouseButton) -> String {
    match button {
        MouseButton::Left => "left mouse".into(),
        MouseButton::Right => "right mouse".into(),
        MouseButton::Middle => "middle mouse".into(),
        MouseButton::Back => "mouse back".into(),
        MouseButton::Forward => "mouse forward".into(),
        MouseButton::Other(number) => format!("mouse {number}"),
    }
}

fn pad(button: GamepadButton) -> String {
    let named = match button {
        GamepadButton::South => "Cross",
        GamepadButton::East => "Circle",
        GamepadButton::North => "Triangle",
        GamepadButton::West => "Square",
        GamepadButton::C => "C",
        GamepadButton::Z => "Z",
        GamepadButton::LeftTrigger => "L1",
        GamepadButton::LeftTrigger2 => "L2",
        GamepadButton::RightTrigger => "R1",
        GamepadButton::RightTrigger2 => "R2",
        GamepadButton::Select => "Select",
        GamepadButton::Start => "Start",
        GamepadButton::Mode => "Home",
        GamepadButton::LeftThumb => "L3",
        GamepadButton::RightThumb => "R3",
        GamepadButton::DPadUp => "d-pad up",
        GamepadButton::DPadDown => "d-pad down",
        GamepadButton::DPadLeft => "d-pad left",
        GamepadButton::DPadRight => "d-pad right",
        GamepadButton::Other(number) => return format!("button {number}"),
    };
    named.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_read_as_running_text() {
        let settings = InputSettings::default();
        let keys = KeyNames::default();
        let of = |action| bindings_of(&settings, &keys, Control::Action(action));
        assert_eq!(of(Action::Jump), "Space / Cross");
        assert_eq!(of(Action::Strafe), "Left Shift / L2 or R2");
        assert_eq!(of(Action::FirstPerson), "right mouse / L1");
        assert_eq!(of(Action::LockOn), "L2 + R2");
        assert_eq!(of(Action::Crouch), "Left Ctrl / R1");
        assert_eq!(
            bindings_of(&settings, &keys, Control::Move(MoveKey::Forward)),
            "W"
        );
        let key = |code| binding(Binding::Key(code), &keys);
        assert_eq!(key(KeyCode::Digit3), "3");
        assert_eq!(key(KeyCode::Numpad3), "Num 3");
        assert_eq!(key(KeyCode::F5), "F5");
        assert_eq!(capitalised("left mouse"), "Left mouse");
    }

    #[test]
    fn an_action_with_nothing_bound_says_so() {
        let mut settings = InputSettings::default();
        settings.bindings.insert(Action::Map, Vec::new());
        assert_eq!(
            bindings_of(
                &settings,
                &KeyNames::default(),
                Control::Action(Action::Map)
            ),
            "unbound"
        );
    }

    #[test]
    fn keys_take_the_names_their_layout_types() {
        let settings = InputSettings::default();
        let mut keys = KeyNames::default();
        let typed = |text: &str| Key::Character(text.into());
        // AZERTY: W's place types z, A's q.
        assert!(keys.learn(KeyCode::KeyW, &typed("z")));
        assert!(keys.learn(KeyCode::KeyA, &typed("q")));
        assert!(!keys.learn(KeyCode::KeyW, &typed("z")));
        assert!(keys.learn(KeyCode::Semicolon, &typed("m")));
        let move_key = |key| bindings_of(&settings, &keys, Control::Move(key));
        assert_eq!(move_key(MoveKey::Forward), "Z");
        assert_eq!(move_key(MoveKey::Left), "Q");
        assert_eq!(move_key(MoveKey::Back), "S");
        assert_eq!(binding(Binding::Key(KeyCode::Semicolon), &keys), "M");
        // QWERTZ's ß stays one sign; the digits and keys typing nothing keep their names.
        assert!(keys.learn(KeyCode::Minus, &typed("ß")));
        assert_eq!(binding(Binding::Key(KeyCode::Minus), &keys), "ß");
        assert!(keys.learn(KeyCode::Backslash, &typed("µ")));
        assert_eq!(binding(Binding::Key(KeyCode::Backslash), &keys), "µ");
        assert!(!keys.learn(KeyCode::Digit1, &typed("&")));
        assert!(!keys.learn(KeyCode::KeyQ, &Key::Dead(Some('^'))));
        // Back on QWERTY a key takes its new name, which is kept too.
        assert!(keys.learn(KeyCode::KeyW, &typed("w")));
        assert_eq!(binding(Binding::Key(KeyCode::KeyW), &keys), "W");
        let saved = keys.to_saved();
        assert_eq!(saved.get("KeyA").map(String::as_str), Some("Q"));
        assert_eq!(saved.get("KeyW").map(String::as_str), Some("W"));
        assert_eq!(KeyNames::from_saved(&saved), keys);
        let mut odd = saved.clone();
        odd.insert("NoSuchKey".into(), "?".into());
        assert_eq!(KeyNames::from_saved(&odd), keys);
    }

    #[test]
    fn one_press_names_the_rest_of_the_layout() {
        let typed = |text: &str| Key::Character(text.into());
        let name = |keys: &KeyNames, key| binding(Binding::Key(key), keys);
        // Nothing is guessed while the US layout still agrees.
        let mut keys = KeyNames::default();
        assert!(keys.learn(KeyCode::KeyS, &typed("s")));
        assert_eq!(keys.guessed, BTreeMap::new());
        // AZERTY's Z in W's place names its letters, and the signs French and Belgian
        // keyboards share; where they differ, the US name stays.
        let mut keys = KeyNames::default();
        assert!(keys.learn(KeyCode::KeyW, &typed("z")));
        assert_eq!(name(&keys, KeyCode::KeyQ), "A");
        assert_eq!(name(&keys, KeyCode::KeyA), "Q");
        assert_eq!(name(&keys, KeyCode::Semicolon), "M");
        assert_eq!(name(&keys, KeyCode::KeyM), ",");
        assert_eq!(name(&keys, KeyCode::Quote), "Ù");
        assert_eq!(name(&keys, KeyCode::Slash), "/");
        assert_eq!(name(&keys, KeyCode::KeyD), "D");
        // A press the guess got wrong wins, and re-guesses the rest.
        assert!(keys.learn(KeyCode::Slash, &typed("=")));
        assert_eq!(name(&keys, KeyCode::Slash), "=");
        assert_eq!(name(&keys, KeyCode::Backslash), "µ");
        // The guess comes back with the saved names.
        assert_eq!(KeyNames::from_saved(&keys.to_saved()), keys);
        // QWERTZ narrows as the presses tell the German, Swiss German and Swiss French apart.
        let mut keys = KeyNames::default();
        assert!(keys.learn(KeyCode::KeyY, &typed("z")));
        assert_eq!(name(&keys, KeyCode::KeyZ), "Y");
        assert_eq!(name(&keys, KeyCode::Semicolon), ";");
        assert!(keys.learn(KeyCode::Semicolon, &typed("ö")));
        assert_eq!(name(&keys, KeyCode::Quote), "Ä");
        assert_eq!(name(&keys, KeyCode::Minus), "-");
        assert!(keys.learn(KeyCode::Backslash, &typed("#")));
        assert_eq!(name(&keys, KeyCode::Minus), "ß");
        // A layout none of them matches guesses nothing.
        let mut keys = KeyNames::default();
        assert!(keys.learn(KeyCode::KeyW, &typed("z")));
        assert!(keys.learn(KeyCode::KeyQ, &typed("q")));
        assert_eq!(keys.guessed, BTreeMap::new());
    }

    #[test]
    fn every_layout_names_every_place() {
        let mut seen = std::collections::BTreeSet::new();
        for layout in LAYOUTS {
            let names = layout_names(layout);
            assert_eq!(names.len(), PLACES.len(), "{layout}");
            assert!(seen.insert(names), "{layout} is listed twice");
        }
    }

    #[test]
    fn every_action_has_a_name() {
        let mut seen = std::collections::BTreeSet::new();
        for action in Action::ALL {
            assert!(
                seen.insert(self::action(action)),
                "{action:?} shares its name"
            );
        }
    }
}
