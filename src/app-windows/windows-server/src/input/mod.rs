//! Input into the guest, and what the host asks of a window: raise, resize,
//! close.
//!
//! The pointer goes by position on the guest's screen: where the window
//! is now, plus where in it. Keys go by their place on the keyboard, as
//! scan codes, so a shortcut works on any layout; a key that types a
//! character goes as that character instead, so what the person's layout
//! printed is what comes out whatever layout the guest has.

mod keyboard;
mod pointer;
mod window;

use std::collections::HashMap;

use enigo::{Enigo, Settings};

use crate::keymap::Press;

pub use window::Windows;

/// How a key that is down went in, so its release matches.
enum Held {
    Press(Press),
    Typed,
}

/// One connection's pointer and keyboard.
pub struct Input {
    enigo: Option<Enigo>,
    held: HashMap<u32, Held>,
}

impl Input {
    pub fn new() -> Self {
        let enigo = Enigo::new(&Settings::default())
            .inspect_err(|e| eprintln!("input: {e}"))
            .ok();
        Input {
            enigo,
            held: HashMap::new(),
        }
    }
}
