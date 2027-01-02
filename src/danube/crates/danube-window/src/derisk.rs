//! Danube's page, tabs and navigation as derisk global menus, the way
//! every derisk app puts its menus in the top bar and the command palette:
//! one line of JSON per request on derisk's agent socket (`agent.sock`,
//! published.rs), `register_menu` for the window,
//! and `{"event":"menu","item":...}` lines back when one is picked. The
//! window has no toolbar of its own: what a browser's would show (the
//! address, whether the page is secure, the ad blocking in force) is the
//! Page menu, and the address bar is the palette itself, which Danube
//! asks derisk to show (`dispatch` of the `palette` action) for Ctrl+L.
//! The palette's own Tabs and Extensions headings come from the second
//! thing Danube registers, `register_palette`: its tabs (and, once there
//! are any, its extensions) as data for derisk's bundled browser palette
//! plugin, which turns them into palette rows and sends what is picked
//! back as `{"event":"palette","source":"danube","command":{...}}`: a tab
//! to activate or close, a new tab, or an address typed in the palette to
//! open. Registering again replaces the data, and derisk drops it when
//! the connection closes.
//!
//! The history and the bookmarks are two more menus (library.rs), which
//! the palette searches as it does every menu's items.
//!
//! derisk names windows by its own ids, so Danube finds its window in
//! derisk's `state` by app id and title. The window sends an [`Update`]
//! whenever its title or tabs change, and this thread runs until the
//! window drops its end of that channel. Outside a derisk session there is
//! no socket, and the thread just keeps trying once a second.

mod commands;
mod connection;
mod library;
mod menus;
mod palette;
#[cfg(test)]
mod tests;

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError};

pub use commands::neighbour;

use crate::published::Folder;
use connection::session;
use danube_shared::{library::Page, Commands, ExtensionInfo, Tab, TabId};

pub const APP_ID: &str = "org.losos.Danube";
const PREFIX: &str = "danube.";

/// What the menus are built from: the window's title, which pairs it with
/// derisk's window, its tabs, and how many content blocker rule sets are
/// in force. `palette` counts the times the window asked for derisk's
/// palette (Ctrl+L); it only ever grows, so a count seen once is not
/// acted on again, and updates that coalesce in the channel lose nothing.
#[derive(Default)]
pub struct Update {
    pub title: String,
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub filters: usize,
    pub palette: u64,
    pub extensions: Vec<ExtensionInfo>,
    /// The newest pages in the history, and the bookmarks.
    pub history: Vec<Page>,
    pub bookmarks: Vec<Page>,
}

fn connect() -> Option<UnixStream> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    Folder::places(&runtime, "agent.sock")
        .iter()
        .find_map(|socket| UnixStream::connect(socket).ok())
}

/// Keeps derisk's menus in step with the tabs until the window is gone.
pub fn run(commands: &Commands, updates: &Receiver<Update>) {
    let mut current = Update::default();
    loop {
        if let Some(stream) = connect() {
            if session(commands, updates, &mut current, stream).is_err() {
                return;
            }
        }
        // A second's wait for derisk, spent taking the window's updates.
        match updates.recv_timeout(Duration::from_secs(1)) {
            Ok(update) => current = update,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
