//! Input into the guest, through `SendInput`, and what the host asks of a
//! window: raise, resize, close.
//!
//! The pointer goes by position on the guest's screen: where the window
//! is now, plus where in it. Keys go by their place on the keyboard, as
//! scan codes, so a shortcut works on any layout; a key that types a
//! character goes as that character instead (`KEYEVENTF_UNICODE`), so what
//! the person's layout printed is what comes out whatever layout the guest
//! has.

mod events;
mod keyboard;
mod pointer;
mod window;

pub use keyboard::{text, Keyboard};
pub use pointer::PointerState;
pub use window::{close, escape, raise, resize};
