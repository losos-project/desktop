//! What the window (danube-window) and WebKit (danube-engine) hand each
//! other. They run on two threads: WebKit on the process's main thread under
//! GLib's main loop, the window on its own under winit's. Two bounded
//! channels join them and nothing is locked: the window sends [`Command`]s,
//! WebKit sends [`Event`]s, and the window keeps its own picture of the tabs
//! from them.

#![forbid(unsafe_code)]

pub mod config;
pub mod downloads;
pub mod frame;
pub mod input;
pub mod library;
pub mod permissions;
pub mod waker;

mod channel;
mod command;
mod event;

pub use channel::{Commands, Events};
pub use command::{Command, DownloadCommand, ExtCommand, Pin};
pub use event::{Event, ExtensionInfo, Shortcut};

/// A tab, as long as it is open. Never reused.
pub type TabId = u64;

/// Whether a tab's history has a page before and after this one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CanGo {
    pub back: bool,
    pub forward: bool,
}

/// What the window shows for one tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    pub uri: String,
    /// 0 to 1 while loading.
    pub progress: f64,
    pub loading: bool,
    pub can_go: CanGo,
    /// An https page whose certificate checked out.
    pub secure: bool,
    /// Its web process died; the page shows nothing until reloaded.
    pub crashed: bool,
}

impl Tab {
    /// What the window and its title call the tab: its title, else its
    /// host, else "New tab".
    #[must_use]
    pub fn label(&self) -> String {
        if !self.title.is_empty() {
            self.title.clone()
        } else if !self.uri.is_empty() && self.uri != "about:blank" {
            config::host(&self.uri)
        } else {
            "New tab".into()
        }
    }
}

/// A site asking for something only the person may grant.
#[derive(Clone, Debug)]
pub struct PermissionAsk {
    pub id: u64,
    pub tab: TabId,
    /// The host asking, as shown and as remembered.
    pub host: String,
    pub kind: crate::permissions::Kind,
}

/// A site asking for a security key (danube-webauthn), as its bar shows it.
#[derive(Clone, Debug)]
pub struct KeyAsk {
    pub id: u64,
    pub tab: TabId,
    /// The host asking, which the bar names.
    pub host: String,
    pub op: danube_webauthn::Op,
    pub status: danube_webauthn::Status,
}
