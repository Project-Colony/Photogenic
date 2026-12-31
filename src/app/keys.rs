//! What each key does.
//!
//! Digits go by the place of the key and not by its letter: on a French
//! keyboard they need Shift. Letters go by what is written on the key.

use crate::engine::editor::Tool;
use iced::Vector;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Event, Key, Modifiers};

/// A key that no field and no button took.
#[derive(Debug, Clone, PartialEq)]
pub struct Press {
    pub key: Key,
    pub physical: Physical,
    pub modifiers: Modifiers,
    pub is_repeated: bool,
}

impl Press {
    pub fn read(event: &Event) -> Option<Self> {
        match event {
            Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                repeat,
                ..
            } => Some(Self {
                key: key.clone(),
                physical: *physical_key,
                modifiers: *modifiers,
                is_repeated: *repeat,
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Enter: done, or yes to what is asked.
    Accept,
    Escape,
    Copy,
    Save,
    SaveAs,
    Undo,
    Redo,
    Delete,
    /// The arrow keys: one pixel, ten with Shift.
    Step(Vector),
    /// Presses and releases the pointer of the keyboard.
    Space,
    /// The same tool again opens its variants, then goes to the next one.
    Tool(Tool),
    Thicker(bool),
    SelectAll,
    Duplicate,
    /// Page Up: above the next object. Page Down: below the one before.
    Reorder(bool),
    /// Tab: the next control, or the one before.
    Focus(bool),
    Fit,
    RealSize,
    ZoomIn,
    ZoomOut,
    NextScreen,
    Browse,
    Paste,
    /// R: the last frame, during a choice.
    Again,
    /// W: the lit window alone. With Shift, it stays transparent.
    Alone(bool),
    /// D: the same choice a little later.
    Later,
    /// S: what is chosen next is captured while it scrolls, or no longer.
    Scroll,
    /// C: the colour under the pointer.
    CopyColour,
    CopyFile,
    /// P: the photo stays on the screen.
    Keep,
    /// G: the table of all the photos, or back to the picture.
    Album,
    /// Ctrl+F, on the table.
    Search,
    /// Home and End, on the table.
    End(bool),
    /// Nothing is chosen on the table any more.
    LetGo,
    /// Ctrl+N: a new capture.
    New,
    /// Alt+Enter: done, in a white frame.
    AsPhoto,
    Hide,
    Help,
    Preferences,
    FullScreen,
    Close,
}

/// `is_typing` is true while a text is typed: a key without Ctrl belongs to it,
/// even when the field has lost the keyboard.
pub fn action(press: &Press, is_typing: bool) -> Option<Action> {
    let shift = press.modifiers.shift();
    if press.modifiers.command() {
        return with_command(press, shift);
    }
    if press.modifiers.alt() || press.modifiers.logo() {
        let is_photo = press.key == Key::Named(Named::Enter) && !press.is_repeated;
        return (is_photo && press.modifiers == Modifiers::ALT).then_some(Action::AsPhoto);
    }
    if let Key::Named(named) = press.key {
        let step = if shift { 10.0 } else { 1.0 };
        let action = match named {
            Named::Escape => Action::Escape,
            Named::Tab => Action::Focus(!shift),
            Named::F1 => Action::Help,
            Named::F11 => Action::FullScreen,
            _ if is_typing => return None,
            Named::Enter => Action::Accept,
            Named::Space => Action::Space,
            Named::Delete | Named::Backspace => Action::Delete,
            Named::ArrowLeft => Action::Step(Vector::new(-step, 0.0)),
            Named::ArrowRight => Action::Step(Vector::new(step, 0.0)),
            Named::ArrowUp => Action::Step(Vector::new(0.0, -step)),
            Named::ArrowDown => Action::Step(Vector::new(0.0, step)),
            Named::PageUp if shift => Action::Thicker(true),
            Named::PageDown if shift => Action::Thicker(false),
            Named::PageUp => Action::Reorder(true),
            Named::PageDown => Action::Reorder(false),
            Named::Home => Action::End(false),
            Named::End => Action::End(true),
            _ => return None,
        };
        // A key held down only moves things. It never ends the work.
        let can_repeat = matches!(
            action,
            Action::Step(_)
                | Action::Focus(_)
                | Action::Delete
                | Action::Thicker(_)
                | Action::Reorder(_)
        );
        return (can_repeat || !press.is_repeated).then_some(action);
    }
    if is_typing || press.is_repeated {
        return None;
    }
    if let Some(digit) = digit(press)
        && let Some(tool) = digit.checked_sub(1).and_then(|index| Tool::ALL.get(index))
    {
        return Some(Action::Tool(*tool));
    }
    match &press.key {
        Key::Character(letter) => match letter.to_lowercase().as_str() {
            "h" => Some(Action::Hide),
            "m" => Some(Action::NextScreen),
            "g" => Some(Action::Album),
            "p" => Some(Action::Keep),
            "r" => Some(Action::Again),
            "w" => Some(Action::Alone(shift)),
            "d" => Some(Action::Later),
            "s" => Some(Action::Scroll),
            "c" => Some(Action::CopyColour),
            "?" => Some(Action::Help),
            // The key that needs Shift for "?" on a French or American keyboard.
            "," | "/" if shift => Some(Action::Help),
            _ => None,
        },
        _ => None,
    }
}

fn with_command(press: &Press, shift: bool) -> Option<Action> {
    match digit(press) {
        Some(0) => return Some(Action::Fit),
        Some(1) => return Some(Action::RealSize),
        _ => {}
    }
    if press.key == Key::Named(Named::Enter) && !press.is_repeated {
        return Some(Action::Accept);
    }
    let latin = press
        .key
        .to_latin(press.physical)
        .map(|letter| letter.to_ascii_lowercase());
    let repeats = match (latin, &press.key) {
        (Some('z'), _) if shift => Some(Action::Redo),
        (Some('z'), _) => Some(Action::Undo),
        (Some('y'), _) => Some(Action::Redo),
        (_, Key::Character(sign)) if sign == "+" || sign == "=" => Some(Action::ZoomIn),
        (_, Key::Character(sign)) if sign == "-" => Some(Action::ZoomOut),
        _ => None,
    };
    if repeats.is_some() || press.is_repeated {
        return repeats;
    }
    match latin? {
        'a' => Some(Action::SelectAll),
        'd' => Some(Action::Duplicate),
        'c' if shift => Some(Action::CopyFile),
        'c' => Some(Action::Copy),
        's' if shift => Some(Action::SaveAs),
        's' => Some(Action::Save),
        'f' => Some(Action::Search),
        'n' => Some(Action::New),
        'o' => Some(Action::Browse),
        'v' => Some(Action::Paste),
        'w' | 'q' => Some(Action::Close),
        ',' => Some(Action::Preferences),
        _ => None,
    }
}

/// The letter or the digit that starts a search, in small letters.
pub fn typed(press: &Press) -> Option<String> {
    if let Some(digit) = typed_digit(press) {
        return Some(digit.to_string());
    }
    let modifiers = press.modifiers;
    let Key::Character(letter) = &press.key else {
        return None;
    };
    let is_letter = letter.chars().all(char::is_alphanumeric);
    let is_free = !modifiers.command() && !modifiers.alt() && !modifiers.logo();
    (is_letter && is_free && !press.is_repeated).then(|| letter.to_lowercase())
}

/// The digit that a key has, whatever it writes: a French keyboard writes
/// digits with Shift only.
pub fn typed_digit(press: &Press) -> Option<usize> {
    let has_command = press.modifiers.command() || press.modifiers.alt() || press.modifiers.logo();
    digit(press).filter(|_| !has_command)
}

fn digit(press: &Press) -> Option<usize> {
    // Without NumLock, 8 on the numeric keypad is an arrow.
    let (Physical::Code(code), Key::Character(_)) = (press.physical, &press.key) else {
        return None;
    };
    [
        [Code::Digit0, Code::Numpad0],
        [Code::Digit1, Code::Numpad1],
        [Code::Digit2, Code::Numpad2],
        [Code::Digit3, Code::Numpad3],
        [Code::Digit4, Code::Numpad4],
        [Code::Digit5, Code::Numpad5],
        [Code::Digit6, Code::Numpad6],
        [Code::Digit7, Code::Numpad7],
        [Code::Digit8, Code::Numpad8],
        [Code::Digit9, Code::Numpad9],
    ]
    .iter()
    .position(|keys| keys.contains(&code))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, code: Code, modifiers: Modifiers) -> Press {
        Press {
            key,
            physical: Physical::Code(code),
            modifiers,
            is_repeated: false,
        }
    }

    fn letter(letter: &str, code: Code, modifiers: Modifiers) -> Press {
        press(Key::Character(letter.into()), code, modifiers)
    }

    #[test]
    fn digits_go_by_place_on_a_french_keyboard() {
        let none = Modifiers::empty();
        // The key 6 writes "-" without Shift, and 2 writes "é".
        assert_eq!(
            action(&letter("-", Code::Digit6, none), false),
            Some(Action::Tool(Tool::Mask))
        );
        assert_eq!(
            action(&letter("é", Code::Digit2, none), false),
            Some(Action::Tool(Tool::Arrow))
        );
        assert_eq!(
            action(&letter("à", Code::Digit0, Modifiers::COMMAND), false),
            Some(Action::Fit)
        );
        assert_eq!(action(&letter("à", Code::Digit0, none), false), None);

        // For a size, every digit counts.
        assert_eq!(typed_digit(&letter("ç", Code::Digit9, none)), Some(9));
        assert_eq!(typed_digit(&letter("0", Code::Numpad0, none)), Some(0));
        let command = letter("&", Code::Digit1, Modifiers::COMMAND);
        assert_eq!(typed_digit(&command), None);
        assert_eq!(typed_digit(&letter("a", Code::KeyQ, none)), None);

        // The numeric keypad without NumLock.
        let up = press(Key::Named(Named::ArrowUp), Code::Numpad8, none);
        assert_eq!(typed_digit(&up), None);
        assert!(matches!(action(&up, false), Some(Action::Step(_))));
        let command = Modifiers::COMMAND;
        let insert = press(Key::Named(Named::Insert), Code::Numpad0, command);
        assert_eq!(action(&insert, false), None);
    }

    #[test]
    fn a_text_keeps_its_letters_and_leaves_the_commands() {
        let none = Modifiers::empty();
        for key in [
            letter("h", Code::KeyH, none),
            letter("é", Code::Digit2, none),
            press(Key::Named(Named::Enter), Code::Enter, none),
            press(Key::Named(Named::ArrowLeft), Code::ArrowLeft, none),
            press(Key::Named(Named::Delete), Code::Delete, none),
            press(Key::Named(Named::PageUp), Code::PageUp, none),
        ] {
            assert_eq!(action(&key, true), None, "{key:?}");
            assert!(action(&key, false).is_some(), "{key:?}");
        }
        let save = letter("s", Code::KeyS, Modifiers::COMMAND);
        assert_eq!(action(&save, true), Some(Action::Save));
        let escape = press(Key::Named(Named::Escape), Code::Escape, none);
        assert_eq!(action(&escape, true), Some(Action::Escape));
    }

    #[test]
    fn letters_go_by_what_is_written_and_a_held_key_does_not_end_the_work() {
        // On a French keyboard, "z" is where an American one has "w".
        let undo = letter("z", Code::KeyW, Modifiers::COMMAND);
        assert_eq!(action(&undo, false), Some(Action::Undo));
        let redo = letter("Z", Code::KeyW, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(action(&redo, false), Some(Action::Redo));

        let mut enter = press(Key::Named(Named::Enter), Code::Enter, Modifiers::empty());
        assert_eq!(action(&enter, false), Some(Action::Accept));
        enter.is_repeated = true;
        assert_eq!(action(&enter, false), None);
        let mut arrow = press(
            Key::Named(Named::ArrowUp),
            Code::ArrowUp,
            Modifiers::empty(),
        );
        arrow.is_repeated = true;
        assert!(action(&arrow, false).is_some());
    }
}
