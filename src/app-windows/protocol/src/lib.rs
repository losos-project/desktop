//! The wire between a guest's app server and the host's `app-windows`
//! (docs/app-windows.md).
//!
//! A guest system, macOS in a machine or on a Mac nearby, runs a server that
//! lists its apps, starts them, sends each of its windows as a video stream
//! and takes input back for it. The host shows each of those windows as a
//! window of its own. Nothing in here is particular to macOS: a guest maps
//! keys from the Linux key codes the host sends to its own, as Android's
//! would without mapping at all, and says in [`Welcome::missing`] what it
//! still needs someone to allow before it can see and drive its windows.
//!
//! Every message is a little-endian `u32` length, a type byte, then
//! `length - 1` bytes of payload. Control messages carry JSON; video carries
//! a fixed binary header and H.264 in Annex B, the framing any decoder takes
//! without knowing the encoder's own.

mod exchange;
mod guest;
mod input;
mod menu;
mod message;
pub mod secure;
mod window;
mod wire;

pub use exchange::{Clipboard, FileData, FileRef, FileSaved, FileStart, FILE_PIECE};
pub use guest::{AppInfo, ErrorMessage, Hello, Launch, Welcome};
pub use input::{modifiers, Button, Key, Pointer, Scroll, Text};
pub use menu::{ActivateMenu, Menu, MenuEntry, Menus};
pub use message::Message;
pub use window::{Resize, Video, WindowInfo, WindowKind, WindowRef};
pub use wire::{read, read_up_to, write};

/// The version both ends speak. A client with another is told so and let
/// go rather than misreading what follows.
pub const VERSION: u32 = 2;

/// The port servers listen on when nobody says otherwise.
pub const DEFAULT_PORT: u16 = 7180;

/// The largest message either end takes. A keyframe of a 6K window is a
/// few megabytes; a length beyond this is a stream out of step, not video.
pub const MAX_MESSAGE: usize = 64 << 20;
