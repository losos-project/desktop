//! What every guest's app server has in common (docs/app-windows.md): who
//! may connect, what each connection asked for, and the messages that mean
//! the same on any guest. `macos-app-server` and `windows-app-server` each
//! implement [`Guest`] for what differs: listing and starting apps, tracking
//! and capturing windows, and posting input.
//!
//! Each connection has a thread that reads it and one that writes it, the
//! writer fed through a bounded channel. Control messages wait for room in
//! it; video does not, so a client that falls behind loses pictures, not
//! its windows' comings and goings, and gets a keyframe once it has caught
//! up ([`Hub::video`]).

mod clipboard;
mod connection;
mod deadline;
mod dispatch;
pub mod files;
mod guest;
mod hub;
mod installer;
mod limit;
mod locked;
mod options;
mod own_files;
mod server;
mod slots;

pub use guest::Guest;
pub use hub::{Hub, Session, Tracked};
pub use installer::Installer;
pub use locked::Locked;
pub use options::Options;
pub use server::serve;
