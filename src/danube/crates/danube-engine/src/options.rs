//! What the binary decides about the engine before it starts.

use std::path::PathBuf;

use crossbeam_channel::Sender;
use danube_shared::{config::Settings, downloads::Request};

use crate::runtime;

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
    /// aria2's thread (danube-shared), which fetches what WebKit would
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
