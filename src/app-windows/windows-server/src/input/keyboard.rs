//! Keys, and text typed as it is.

use enigo::{Direction, Key, Keyboard};

use super::{Held, Input};
use crate::keymap::{Keys, Press};

impl Input {
    fn send(&mut self, press: Press, direction: Direction) {
        let Some(enigo) = self.enigo.as_mut() else {
            return;
        };
        let _ = match press {
            Press::Scan(scan) => enigo.raw(scan, direction),
            Press::Virtual(key) => enigo.key(Key::Other(key), direction),
        };
    }

    /// The character a key press types, if it types one and is not part of
    /// a shortcut.
    fn typed(code: u32, modifiers: u32, text: Option<&str>) -> Option<&str> {
        let mut chars = text?.chars();
        let single = matches!((chars.next(), chars.next()), (Some(c), None)
            if !c.is_control() && !c.is_whitespace());
        (single && !Keys::is_modifier(code) && !Keys::is_shortcut(modifiers)).then_some(text?)
    }

    pub fn key(&mut self, code: u32, pressed: bool, modifiers: u32, text: Option<&str>) {
        if !pressed {
            match self.held.remove(&code) {
                Some(Held::Press(press)) => self.send(press, Direction::Release),
                Some(Held::Typed) => {}
                None => {
                    if let Some(press) = Keys::press(code) {
                        self.send(press, Direction::Release);
                    }
                }
            }
        } else if let Some(text) = Self::typed(code, modifiers, text) {
            if let Some(enigo) = self.enigo.as_mut() {
                let _ = enigo.text(text);
            }
            self.held.insert(code, Held::Typed);
        } else if let Some(press) = Keys::press(code) {
            self.send(press, Direction::Press);
            self.held.insert(code, Held::Press(press));
        }
    }

    /// Lets go of every key still held down.
    pub fn release_all(&mut self) {
        let codes: Vec<u32> = self.held.keys().copied().collect();
        for code in codes {
            self.key(code, false, 0, None);
        }
    }

    /// Types text as it is, for what the host's layout or input method
    /// composed.
    pub fn text(&mut self, text: &str) {
        for (i, line) in text.split(['\n', '\r']).enumerate() {
            if i > 0 {
                self.send(Press::Scan(0x1C), Direction::Click);
            }
            if let Some(enigo) = self.enigo.as_mut() {
                let _ = enigo.text(line);
            }
        }
    }

    /// Presses and releases Escape, which closes a menu.
    pub fn escape(&mut self) {
        self.send(Press::Scan(0x01), Direction::Click);
    }
}
