//! What the threads share: the blocklist, the upstreams and the encrypted
//! DNS settings, and reading each again.

use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use tracing::{info, warn};

use super::switch::{Encrypted, Switch};
use crate::rules::Blocklist;
use crate::upstreams::load_upstreams;

/// What every query is checked and forwarded against, reloaded in place.
pub(super) struct State {
    pub(super) blocklist: Blocklist,
    pub(super) upstreams: Vec<SocketAddr>,
    /// Encrypted DNS, while it is on.
    pub(super) encrypted: Option<Encrypted>,
}

pub(super) struct Shared {
    pub(super) state: RwLock<State>,
    pub(super) list: PathBuf,
    pub(super) switch: Switch,
    /// Our own addresses, never forwarded to: NetworkManager and resolved
    /// list us among their servers.
    pub(super) own: Vec<SocketAddr>,
    /// When the upstreams were last read.
    pub(super) refreshed: Mutex<Instant>,
    /// Until when names go to the network's server for a captive portal,
    /// and when one was last checked for.
    pub(super) portal_until: Mutex<Option<Instant>>,
    pub(super) portal_checked: Mutex<Option<Instant>>,
}

pub(super) fn modified(path: &std::path::Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub(super) fn load_list(path: &std::path::Path) -> Blocklist {
    match fs::read_to_string(path) {
        Ok(text) => {
            let list = Blocklist::read(&text);
            info!(domains = list.len(), "loaded the blocklist");
            list
        }
        Err(error) => {
            // Before the first update there is nothing to block yet;
            // forwarding still works.
            warn!(path = %path.display(), %error, "no blocklist yet; forwarding everything");
            Blocklist::default()
        }
    }
}

/// Reads the upstreams again, unless that was done within `gap`; true if
/// they changed.
pub(super) fn refresh_upstreams(shared: &Shared, gap: Duration) -> bool {
    {
        let Ok(mut refreshed) = shared.refreshed.try_lock() else {
            return false;
        };
        if refreshed.elapsed() < gap {
            return false;
        }
        *refreshed = Instant::now();
    }
    let upstreams = load_upstreams(&shared.own);
    let Ok(mut state) = shared.state.write() else {
        return false;
    };
    let changed = state.upstreams != upstreams;
    state.upstreams = upstreams;
    changed
}
