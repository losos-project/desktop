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
use crate::panel::Input;

/// A key of a USB keyboard.
pub struct Key;

impl Key {
    /// Linux's code for each number from 4 on, as the kernel's `usbkbd` has
    /// them: the letters, the digits, and so on up to F12 and the keypad.
    const CODES: [u8; 97] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 43, 39,
        40, 41, 51, 52, 53, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 99, 70, 119, 110,
        102, 104, 111, 107, 109, 106, 105, 108, 103, 69, 98, 55, 74, 78, 96, 79, 80, 81, 75, 76,
        77, 71, 72, 73, 82, 83, 86,
    ];

    /// The same for the modifiers, from 224 on.
    const MODIFIERS: [u8; 8] = [29, 42, 56, 125, 97, 54, 100, 126];

    /// The number of the key with Linux's `code`.
    pub fn number(code: u32) -> Option<u32> {
        let code = u8::try_from(code).ok()?;
        let find = |codes: &[u8], first: u32| {
            let at = codes.iter().position(|&known| known == code)?;
            Some(first + u32::try_from(at).ok()?)
        };
        find(&Self::CODES, 4).or_else(|| find(&Self::MODIFIERS, 224))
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
        if let Some(number) = Key::number(event.raw_code) {
            self.say(Input::Key(number, is_down));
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
        for number in (4..101).chain(224..232) {
            self.say(Input::Key(number, false));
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
mod tests {
    use super::Key;

    #[test]
    fn numbers_keys_as_usb_does() {
        // A, 1, Enter, F12, up and the right Super.
        let keys = [
            (30, 4),
            (2, 0x1E),
            (28, 0x28),
            (88, 0x45),
            (103, 0x52),
            (126, 0xE7),
        ];
        for (code, number) in keys {
            assert_eq!(Key::number(code), Some(number));
        }
        assert_eq!(Key::number(300), None);
    }
}
