//! Keys, and text typed as it is.

use std::collections::HashMap;

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::keymap::{self, Scan};

use super::events::{scan_input, send, unicode_input};

/// How a key that is down went in, so its release matches.
enum Held {
    Scan(Scan),
    Unicode(Vec<u16>),
}

#[derive(Default)]
pub struct Keyboard {
    held: HashMap<u32, Held>,
}

impl Keyboard {
    pub fn key(&mut self, code: u32, pressed: bool, modifiers: u32, text: Option<&str>) {
        if !pressed {
            match self.held.remove(&code) {
                Some(Held::Scan(scan)) => send(&[scan_input(scan, false)]),
                Some(Held::Unicode(units)) => {
                    let ups: Vec<INPUT> = units.iter().map(|u| unicode_input(*u, false)).collect();
                    send(&ups);
                }
                None => {
                    if let Some(scan) = keymap::scan(code) {
                        send(&[scan_input(scan, false)]);
                    }
                }
            }
            return;
        }
        let typed = text
            .filter(|t| {
                let mut chars = t.chars();
                matches!((chars.next(), chars.next()), (Some(c), None)
                    if !c.is_control() && !c.is_whitespace())
            })
            .filter(|_| !keymap::is_modifier(code) && !keymap::is_shortcut(modifiers));
        if let Some(text) = typed {
            let units: Vec<u16> = text.encode_utf16().collect();
            // A repeat of a key already down goes down again, as a held key
            // repeats on a keyboard.
            let downs: Vec<INPUT> = units.iter().map(|u| unicode_input(*u, true)).collect();
            send(&downs);
            self.held.insert(code, Held::Unicode(units));
        } else if let Some(scan) = keymap::scan(code) {
            send(&[scan_input(scan, true)]);
            self.held.insert(code, Held::Scan(scan));
        }
    }

    /// Lets go of everything held: keys a host that went away was holding
    /// would stay down on the guest.
    pub fn release_all(&mut self) {
        let codes: Vec<u32> = self.held.keys().copied().collect();
        for code in codes {
            self.key(code, false, 0, None);
        }
    }
}

/// Types text as it is, for what the host's layout or input method
/// composed.
pub fn text(text: &str) {
    let mut inputs = Vec::new();
    for c in text.chars() {
        if c == '\n' || c == '\r' {
            let enter = Scan {
                code: 0x1C,
                extended: false,
            };
            inputs.push(scan_input(enter, true));
            inputs.push(scan_input(enter, false));
            continue;
        }
        let mut units = [0u16; 2];
        for unit in c.encode_utf16(&mut units) {
            inputs.push(unicode_input(*unit, true));
            inputs.push(unicode_input(*unit, false));
        }
    }
    if !inputs.is_empty() {
        send(&inputs);
    }
}
