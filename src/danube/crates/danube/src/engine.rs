//! WebKit's half of Danube, on the process's main thread under GLib's main
//! loop: one [`WebView`] per tab on WPE's headless display, each frame
//! copied out for the window to draw, the window's input turned into WPE
//! events, the content blockers losos-adblock compiles loaded into every
//! page, the extension runtime (extensions/runtime.rs), and the history
//! and bookmarks (library.rs). Each tab has a
//! content manager of its own, so that a script message from an extension
//! says which tab it came from.
//!
//! The engine lives in a thread-local, since every WebKit object belongs to
//! this thread. Signal handlers are closures that know their tab's id and
//! mostly only send the window an [`Event`] (through [`LINK`], another
//! thread-local); the few that need the engine itself borrow it with
//! [`try_with`] and give up cleanly (deny, block the popup) when a command
//! being handled already has it, which only happens when WebKit emits a
//! signal from inside a call the engine made.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender};

use crate::config::Settings;
use crate::downloads::Request;
use crate::extensions::runtime::{self, Runtime};
use crate::library::Library;
use crate::notify::Notifier;
use crate::permissions::{self, Kind};
use crate::portal::FileChooser;
use crate::shared::{Command, Event, Events, TabId};
use crate::webkit::{
    self, Display, MainLoop, NetworkSession, PermissionRequest, UserContentManager, View, WebView,
};

mod ask;
mod commands;
mod committed;
mod downloads;
mod filters;
mod input;
mod keys;
mod open;
mod policy;
mod report;
mod run;
mod tabs;

use committed::Committed;
use downloads::Downloads;
use filters::Filters;
use keys::Asking;
pub use run::run;

/// How the engine starts.
pub struct Options {
    /// Where the profile lives (cookies, storage), or `None` for a
    /// throwaway one that ends with the process (captive portal).
    pub profile: Option<(PathBuf, PathBuf)>,
    /// losos-adblock's compiled rule sets, or `None` to load none.
    pub adblock: Option<PathBuf>,
    /// Where WebKit keeps the rule sets it compiled from them.
    pub filter_cache: PathBuf,
    /// Where lasting permission answers are kept.
    pub permissions: Option<PathBuf>,
    /// Where downloads go.
    pub downloads: PathBuf,
    /// aria2's thread (downloads.rs), which fetches what WebKit would
    /// have; `None` leaves every download to WebKit.
    pub aria2: Option<Sender<Request>>,
    pub settings: Settings,
    /// What to open first; the home page when empty.
    pub open: Vec<String>,
    /// The extension runtime's, or `None` for a browser without
    /// extensions (captive portal).
    pub extensions: Option<runtime::Options>,
    /// No page makes a sound (the desktop background).
    pub muted: bool,
}

/// One tab: its page and the WPE view drawing it.
pub(crate) struct Entry {
    pub(crate) id: TabId,
    pub(crate) page: WebView,
    pub(crate) view: View,
    /// Its own: the content blockers and extensions' scripts go into each.
    pub(crate) content: UserContentManager,
    /// The address of the page that runs in it, shared with its signals.
    pub(crate) committed: Rc<Committed>,
}

/// What happened to a tab, for the extension runtime.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TabChange {
    Opened(TabId),
    Closed(TabId),
    Activated(TabId),
}

pub(crate) struct Engine {
    commands: Receiver<Command>,
    main_loop: MainLoop,
    display: Display,
    session: NetworkSession,
    settings: webkit::Settings,
    /// The content blockers, which every tab's content manager gets.
    filters: Option<Rc<RefCell<Filters>>>,
    pub(crate) tabs: Vec<Entry>,
    pub(crate) active: Option<TabId>,
    next_tab: TabId,
    pub(crate) size: (i32, i32, f64),
    pub(crate) focused: bool,
    /// Whether the active tab is on screen at all (`Command::Shown`).
    shown: bool,
    muted: bool,
    modifiers: u32,
    buttons: u32,
    pointer: (f64, f64),
    pending: HashMap<u64, (PermissionRequest, String, Kind)>,
    next_permission: u64,
    permissions: permissions::Store,
    /// Sites asking for a security key, by the bar's id (webauthn.rs).
    keys: HashMap<u64, Asking>,
    next_key: u64,
    home: String,
    started: Instant,
    /// What the window last pasted into WebKit's clipboard, so that
    /// putting it there is not mistaken for the page copying it; shared
    /// with the clipboard's handler.
    pasted: Rc<RefCell<Option<String>>>,
    /// The extension runtime, taken out while it runs with the engine
    /// (`runtime::with`).
    pub(crate) extensions: Option<Runtime>,
    /// Tab changes the runtime missed while it was busy (`runtime::notify`).
    pub(crate) tab_changes: Vec<TabChange>,
    downloads: Downloads,
    /// Each download's notification, shared with WebKit's download signals,
    /// and each site's, shared with its tab's.
    notifier: Rc<RefCell<Notifier>>,
    /// Pages' uploads waiting on the desktop's file chooser.
    chooser: Rc<RefCell<FileChooser>>,
    /// The history and bookmarks, shared with each tab's load signals.
    library: Rc<RefCell<Library>>,
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    /// The channel to the window, for signal handlers, which must reach
    /// it even while a command has the engine borrowed.
    static LINK: RefCell<Option<Events>> = const { RefCell::new(None) };
}

pub(crate) fn try_with<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
    ENGINE.with(|e| e.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Tells the window `event`, and repaints it. The window being gone is
/// not an error here: WebKit is about to quit on its command.
pub(crate) fn emit(event: Event) {
    LINK.with(|l| {
        if let Some(link) = l.borrow().as_ref() {
            let _ = link.send(event);
        }
    });
}

/// Sends the engine a command of its own, through the window's channel,
/// for a handler that cannot borrow the engine right now.
pub(crate) fn later(command: Command) {
    LINK.with(|l| {
        if let Some(link) = l.borrow().as_ref() {
            link.defer(command);
        }
    });
}

/// Wakes the main loop to handle the window's commands. Safe from any
/// thread.
pub fn wake() {
    webkit::idle_add(|| {
        let busy = try_with(|e| {
            while let Ok(command) = e.commands.try_recv() {
                e.handle(command);
            }
        })
        .is_none();
        // Busy only if a command's own WebKit call ran the loop; try again.
        busy
    });
}
