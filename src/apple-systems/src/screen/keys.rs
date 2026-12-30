//! The keyboard: Linux's key codes as the numbers USB keyboards send, which
//! is what the system expects of one.

use smithay_client_toolkit::{
    reexports::client::{
        Connection, QueueHandle,
        protocol::{wl_keyboard::WlKeyboard, wl_surface::WlSurface},
    },
    seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
};

use super::Screen;
use crate::{
    panel::{Input, Remote},
    system::System,
};

/// What the keys pressed in the window are to the system.
pub enum Typing {
    Keyboard,
    /// The buttons of the Apple TV's remote, and which are down.
    Remote(Vec<Remote>),
    /// iDroid gives a HomeView none.
    Nothing,
}

impl Typing {
    pub const fn on(system: System) -> Self {
        match system {
            System::Ios | System::Ipados | System::Watchos | System::MacosArm64 => Self::Keyboard,
            System::Tvos => Self::Remote(Vec::new()),
            System::Homeview => Self::Nothing,
        }
    }
}

/// A key of a USB keyboard.
pub struct Key;

impl Key {
    /// Linux's code for each number from 4 on, as the kernel's `usbkbd` has
    /// them: the letters, the digits, and so on up to F12 and the keypad.
    const fn codes() -> [u8; 97] {
        [
            30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47,
            17, 45, 21, 44, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43,
            43, 39, 40, 41, 51, 52, 53, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 99, 70,
            119, 110, 102, 104, 111, 107, 109, 106, 105, 108, 103, 69, 98, 55, 74, 78, 96, 79, 80,
            81, 75, 76, 77, 71, 72, 73, 82, 83, 86,
        ]
    }

    /// The same for the modifiers, from 224 on.
    const fn modifiers() -> [u8; 8] {
        [29, 42, 56, 125, 97, 54, 100, 126]
    }

    /// The number of the key with Linux's `code`.
    pub fn number(code: u32) -> Option<u32> {
        let code = u8::try_from(code).ok()?;
        let find = |codes: &[u8], first: u32| {
            let at = codes.iter().position(|&known| known == code)?;
            Some(first + u32::try_from(at).ok()?)
        };
        find(&Self::codes(), 4).or_else(|| find(&Self::modifiers(), 224))
    }

    /// The remote's button that the key with Linux's `code` stands for.
    pub const fn button(code: u32) -> Option<Remote> {
        match code {
            28 | 96 => Some(Remote::Select),
            1 => Some(Remote::Back),
            102 => Some(Remote::Home),
            57 => Some(Remote::Play),
            103 => Some(Remote::Up),
            108 => Some(Remote::Down),
            105 => Some(Remote::Left),
            106 => Some(Remote::Right),
            _ => None,
        }
    }
}

impl Screen {
    fn key(&mut self, event: &KeyEvent, is_down: bool) {
        if !self.is_on {
            if is_down {
                self.wake();
            }
            return;
        }
        let input = match &mut self.typing {
            Typing::Keyboard => {
                Key::number(event.raw_code).map(|number| Input::Key(number, is_down))
            }
            Typing::Remote(down) => Key::button(event.raw_code).map(|button| {
                down.retain(|other| *other != button);
                if is_down {
                    down.push(button);
                }
                Input::Remote(button, is_down)
            }),
            Typing::Nothing => None,
        };
        if let Some(input) = input {
            self.say(input);
        }
    }
}

impl KeyboardHandler for Screen {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    /// The releases go to the window that has the keyboard next, so every
    /// key that can stay down is let go here.
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
        let up: Vec<Input> = match &mut self.typing {
            Typing::Keyboard => (4..101)
                .chain(224..232)
                .map(|number| Input::Key(number, false))
                .collect(),
            Typing::Remote(down) => down
                .drain(..)
                .map(|button| Input::Remote(button, false))
                .collect(),
            Typing::Nothing => Vec::new(),
        };
        for input in up {
            self.say(input);
        }
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, true);
    }

    /// The system repeats keys itself.
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, false);
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
}

#[cfg(test)]
mod tests;
