//! The host's input for a window: pointer, keys and typed text.

use serde::{Deserialize, Serialize};

/// Modifier bits in [`Key::modifiers`].
pub mod modifiers {
    pub const SHIFT: u32 = 1;
    pub const CONTROL: u32 = 2;
    pub const ALT: u32 = 4;
    /// The logo key, which macOS takes as Command.
    pub const SUPER: u32 = 8;
    pub const CAPS_LOCK: u32 = 16;
}

/// The pointer, at a position in a window's own logical units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pointer {
    pub window: u32,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub window: u32,
    /// 0 primary, 1 secondary, 2 middle.
    pub button: u8,
    pub pressed: bool,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scroll {
    pub window: u32,
    pub x: f64,
    pub y: f64,
    /// Logical units, positive down and right, as Wayland counts them.
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub window: u32,
    /// A Linux key code (linux/input-event-codes.h), which names the key's
    /// place on the keyboard, not what the host's layout prints on it.
    pub code: u32,
    pub pressed: bool,
    /// [`modifiers`] held while it was pressed.
    pub modifiers: u32,
    /// What the host's layout types with it, when it types anything: a
    /// guest whose layout differs still gets the character the person
    /// meant, while shortcuts keep going by position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Text to type as it is, for what the host's layout or input method
/// composes and a key code would get wrong on the guest's layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub window: u32,
    pub text: String,
}
