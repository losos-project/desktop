//! The guest app's menus in derisk's top bar and command palette.
//!
//! derisk shows a window's menus when something registers them over its
//! agent socket (derisk's crates/derisk-ipc/src/ipc.rs). The registering
//! connection owns them and hears each pick as a line of its own, which
//! goes back to the guest as the menu item it names.
//!
//! derisk knows windows by its own ids, so the window is found in its
//! `state` by the app id this program gave it: the focused one, since menus
//! come right after a window takes the focus. On another desktop, or with
//! derisk not running, there is no socket and menus stay in the guest.
//!
//! The same socket floats a new guest window and tiles it again once the
//! guest has resized it to its tile (`Place`, wayland/configure.rs).

mod answers;
mod jobs;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use app_windows_protocol::Menu;
use crossbeam_channel::{bounded, unbounded, Sender};

use crate::link::Link;
use answers::listen;
use jobs::send;

/// A window's menus to put in the bar.
pub struct Register {
    /// The guest's id for the window.
    pub window: u32,
    /// The app id its host window has.
    pub app_id: String,
    pub title: String,
    pub menus: Vec<Menu>,
}

/// A window to float or tile, by derisk's own `float` and `tile` actions.
pub struct Place {
    /// The guest's id for the window.
    pub window: u32,
    pub app_id: String,
    pub title: String,
    pub tile: bool,
}

enum Job {
    Menus(Register),
    Place(Place),
}

#[derive(Clone)]
pub struct Bridge {
    tx: Sender<Job>,
}

impl Bridge {
    pub fn register(&self, register: Register) {
        // A full queue drops this one: newer menus follow, and the guest's
        // pace is not the compositor's to wait for.
        let _ = self.tx.try_send(Job::Menus(register));
    }

    pub fn place(&self, place: Place) {
        let _ = self.tx.try_send(Job::Place(place));
    }
}

fn socket() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("DERISK_AGENT_SOCKET").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("derisk/agent.sock"))
}

/// Connects to derisk, if it runs, and returns where to send menus.
pub fn connect(link: Link) -> Option<Bridge> {
    connect_to(&socket()?, link)
}

fn connect_to(path: &std::path::Path, link: Link) -> Option<Bridge> {
    let stream = UnixStream::connect(path).ok()?;
    let reader = BufReader::new(stream.try_clone().ok()?);
    let (tx, rx) = bounded(256);
    let (answers_tx, answers) = unbounded();
    // derisk's window ids to the guest's, for picks.
    let windows: Arc<Mutex<HashMap<u64, u32>>> = Arc::default();
    let picked = windows.clone();
    thread::Builder::new()
        .name("derisk events".into())
        .spawn(move || listen(reader, &answers_tx, &picked, &link))
        .ok()?;
    thread::Builder::new()
        .name("derisk menus".into())
        .spawn(move || send(stream, &rx, &answers, &windows))
        .ok()?;
    Some(Bridge { tx })
}
