//! The extension runtime: what makes an installed extension run. It lives
//! inside the engine (lib.rs), on WebKit's thread, and has four parts.
//!
//! The `chrome-extension://<id>/` scheme serves an extension's files, each
//! page with the manifest's content security policy, and the page the
//! background scripts or service worker run in, since WebKit has no worker
//! of its own to hand an extension.
//!
//! Content scripts are WebKit user scripts in an isolated world of the
//! extension's own, `ext-<id>`, preceded by api.js, which gives the world
//! `chrome.*`; its CSS is user style sheets. Extension pages (background,
//! popup, offscreen, an options page in a tab, an iframe in a web page) get
//! api.js in the page's own world, allowed only on the extension's origin.
//!
//! Every context api.js runs in registers itself with `hello` and then
//! sends each API call as one script message, answered here: messaging
//! and ports between contexts, tabs and windows, storage (JSON files under
//! `~/.local/share/danube/extension-data/<id>/`), scripting, alarms,
//! downloads, notifications, and the rest. What a context has to be told
//! (a message, a port, an event) waits here until the context asks with
//! `wait`, a script message the runtime answers only once there is
//! something: the one way to reach every frame of every world, since
//! WebKit's evaluate reaches only the main frame, and a web process
//! extension sees only the worlds it created itself.
//!
//! Each tab has a content manager of its own, so a script message says
//! which tab it came from; that is how a content script in any frame knows
//! its tab without the page being able to say otherwise.
//!
//! The background, the popup and an offscreen document are hidden web
//! views of their own; the popup's frames go to the window, which draws
//! them over the page.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::{
    runtime::context::{Context, Kind},
    Engine,
};
use danube_extensions::{access::Access, grants::Grants, manifest, store::Store, token::Secrets};
use danube_shared::TabId;
use danube_webkit::{
    self, Display, NetworkSession, Reply, UserContentManager, WebContext, WebView,
};

mod alarms;
mod api;
mod background;
mod call;
mod content;
mod context;
mod contexts;
mod deliver;
mod enter;
mod frames;
mod loaded;
mod messages;
mod popup;
mod ports;
mod registered;
mod scripting;
mod serve;
mod setup;
mod storage;
mod tabs;
#[cfg(test)]
mod tests;
mod toolbar;
mod views;

pub use enter::{notify, with};

use alarms::Alarm;
use deliver::Done;
use loaded::Loaded;
use messages::Pending;
use ports::Port;
use storage::Area;
use views::ExtView;

pub struct Options {
    pub home: PathBuf,
    pub lang: String,
}

pub struct Runtime {
    store: Store,
    lang: String,
    data: PathBuf,
    display: Display,
    session: NetworkSession,
    /// The extension views' settings: Chrome's User-Agent.
    settings: danube_webkit::Settings,
    /// Each tab's content manager, which content scripts go into, and the
    /// worlds whose script message handler it has: a registration cannot
    /// be repeated, so it is made once per world and kept.
    managers: HashMap<TabId, (UserContentManager, HashSet<String>)>,
    /// Each tab's view, for the extension files its pages may load.
    pages: HashMap<TabId, WebView>,
    /// Kept for the scheme handler it holds.
    _context: WebContext,
    /// Proves a main-world context is a page of the extension it names:
    /// api.js carries it only on that extension's own origin.
    secrets: Secrets,
    grants: Grants,
    loaded: Vec<Loaded>,
    views: Vec<ExtView>,
    next_view: u64,
    contexts: HashMap<String, Context>,
    next_frame_id: u32,
    /// Each context's `wait`, held until there is something to hand it.
    waiters: HashMap<String, Reply>,
    /// What each context has yet to be handed.
    queues: HashMap<String, Vec<Value>>,
    /// Deliveries whose answer someone waits for, by sequence number, with
    /// the context they went to.
    acks: HashMap<u64, (String, Done)>,
    next_seq: u64,
    /// Answers owed by contexts that went away, run once the engine is
    /// free to be passed in (`with`).
    dropped: Vec<Done>,
    /// Contexts the last sweep found not waiting with something queued.
    stale: HashSet<String>,
    pending: HashMap<u64, Pending>,
    next_request: u64,
    ports: HashMap<u64, Port>,
    next_port: u64,
    alarms: HashMap<(String, String), Alarm>,
    storage: HashMap<(String, String), Area>,
    flush_source: Option<u32>,
    /// The file name an extension asked for a download by its URL.
    download_names: HashMap<String, String>,
    next_download: u64,
    next_notification: u64,
    popup: Option<u64>,
    first_views_before: bool,
}

/// JavaScript's `Date.now()`: whole milliseconds since 1970.
fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| (d.as_secs_f64() * 1000.0).floor())
}

impl Runtime {
    fn loaded(&self, id: &str) -> Option<&Loaded> {
        self.loaded.iter().find(|l| l.id == id)
    }

    fn loaded_mut(&mut self, id: &str) -> Option<&mut Loaded> {
        self.loaded.iter_mut().find(|l| l.id == id)
    }

    /// What extension `id` may reach and be told.
    fn access(&self, id: &str) -> Option<Access<'_>> {
        self.loaded(id)
            .map(|l| Access::new(&l.id, &l.manifest, &self.grants))
    }

    fn view(&self, serial: u64) -> Option<&ExtView> {
        self.views.iter().find(|v| v.serial == serial)
    }
}
