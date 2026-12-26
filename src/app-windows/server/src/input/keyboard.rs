//! The keyboard: keys by their place, and text typed as it is.

use app_windows_protocol::modifiers::{ALT, CAPS_LOCK, CONTROL, SHIFT, SUPER};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventFlags, CGEventType};

use super::{post, source};
use crate::keymap;

/// The keys one connection holds down, so that a press of a key already
/// down is marked as the keyboard's own repeat, which apps treat apart from
/// a fresh press (a held arrow scrolls; a held Return does not send twice
/// as fast). Events posted from outside the HID system never repeat on
/// their own, so the host sends the repeats and macOS is told they are.
#[derive(Default)]
pub struct Keyboard {
    held: std::collections::HashSet<u32>,
}

impl Keyboard {
    /// A key going down or up, with the modifiers held at the time and the
    /// text the host's layout types with it.
    pub fn key(&mut self, code: u32, pressed: bool, modifiers: u32, text: Option<&str>) {
        let repeat = if pressed {
            !self.held.insert(code)
        } else {
            self.held.remove(&code);
            false
        };
        key(code, pressed, modifiers, text, repeat);
    }

    /// Lets go of everything, for when the host's window loses the keyboard
    /// while keys are down and their releases will go elsewhere.
    pub fn release_all(&mut self) {
        for code in std::mem::take(&mut self.held) {
            key(code, false, 0, None, false);
        }
    }
}

/// A key going down or up.
pub fn key(code: u32, pressed: bool, modifiers: u32, text: Option<&str>, repeat: bool) {
    let Some(virtual_key) = keymap::mac_key(code) else {
        return;
    };
    let event = CGEvent::new_keyboard_event(source().as_deref(), virtual_key, pressed);
    let mut flags = keymap::mac_flags(modifiers);
    // A modifier's own event carries itself among the flags while down,
    // which is how macOS tells its press from its release.
    if keymap::is_modifier(code) && !pressed {
        flags &= !keymap::mac_flags(modifier_bit(code));
    } else if keymap::is_modifier(code) {
        flags |= keymap::mac_flags(modifier_bit(code));
    }
    if keymap::is_modifier(code) {
        if let Some(event) = &event {
            CGEvent::set_type(Some(event), CGEventType::FlagsChanged);
        }
    }
    // The character the person's own layout gives, so a guest set to
    // another layout types what they meant. Not with Command or Control
    // held: shortcuts go by the key's place, as they do on a Mac.
    let shortcut = modifiers & (CONTROL | SUPER) != 0;
    if let (Some(text), false) = (
        text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)),
        shortcut,
    ) {
        let units: Vec<u16> = text.encode_utf16().take(20).collect();
        unsafe {
            CGEvent::keyboard_set_unicode_string(
                event.as_deref(),
                units.len() as _,
                units.as_ptr(),
            );
        }
    }
    if repeat {
        CGEvent::set_integer_value_field(
            event.as_deref(),
            CGEventField::KeyboardEventAutorepeat,
            1,
        );
    }
    CGEvent::set_flags(event.as_deref(), CGEventFlags(flags));
    post(event);
}

fn modifier_bit(code: u32) -> u32 {
    match code {
        29 | 97 => CONTROL,
        42 | 54 => SHIFT,
        56 | 100 => ALT,
        125 | 126 => SUPER,
        58 => CAPS_LOCK,
        _ => 0,
    }
}

/// Text typed as it is: a key event carrying the characters, which macOS
/// delivers whatever its keyboard layout.
pub fn text(text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    // macOS takes at most 20 UTF-16 units per event.
    for chunk in units.chunks(20) {
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(source().as_deref(), 0, down);
            unsafe {
                CGEvent::keyboard_set_unicode_string(
                    event.as_deref(),
                    chunk.len() as _,
                    chunk.as_ptr(),
                );
            }
            post(event);
        }
    }
}
