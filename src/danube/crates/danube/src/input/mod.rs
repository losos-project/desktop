//! The window's input, turned from GPUI's events into what WPE's view
//! takes: positions relative to the page, buttons by number, and keys as
//! X keysyms, which is how WPE names a key whatever platform it runs on.

mod keys;
mod pointer;

pub use keys::Keys;
pub use pointer::Pointer;

/// One input event for the page, in logical pixels from its top left.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move {
        x: f64,
        y: f64,
    },
    Button {
        x: f64,
        y: f64,
        button: u32,
        pressed: bool,
    },
    /// At the pointer's last position: a wheel event carries none of
    /// `WebKit`'s.
    Scroll {
        dx: f64,
        dy: f64,
        precise: bool,
    },
    Key {
        keyval: u32,
        pressed: bool,
    },
    Leave,
    /// The keyboard modifiers now held, in WPE's bits; carried by every
    /// event after it.
    Modifiers(u32),
}

impl Input {
    /// GPUI's held modifiers in WPE's bits.
    pub fn modifiers(held: gpui::Modifiers) -> Self {
        use crate::ffi::{
            WPE_MODIFIER_KEYBOARD_ALT, WPE_MODIFIER_KEYBOARD_CONTROL, WPE_MODIFIER_KEYBOARD_META,
            WPE_MODIFIER_KEYBOARD_SHIFT,
        };
        let bits = [
            (held.control, WPE_MODIFIER_KEYBOARD_CONTROL),
            (held.shift, WPE_MODIFIER_KEYBOARD_SHIFT),
            (held.alt, WPE_MODIFIER_KEYBOARD_ALT),
            (held.platform, WPE_MODIFIER_KEYBOARD_META),
        ];
        Self::Modifiers(
            bits.into_iter()
                .filter(|(on, _)| *on)
                .fold(0, |all, (_, bit)| all | bit),
        )
    }

    /// Ctrl and the letter `c`, pressed and released: what Copy, Cut and
    /// Paste are to a page that has no clipboard command.
    pub fn ctrl_key(c: char) -> Vec<Self> {
        let keyval = c as u32;
        vec![
            Self::Modifiers(crate::ffi::WPE_MODIFIER_KEYBOARD_CONTROL),
            Self::Key {
                keyval,
                pressed: true,
            },
            Self::Key {
                keyval,
                pressed: false,
            },
            Self::Modifiers(0),
        ]
    }
}
