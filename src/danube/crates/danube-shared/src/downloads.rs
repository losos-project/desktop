//! Downloads through aria2 (docs/danube.md, "Downloads"): WebKit finds out
//! that a response is a file to save, and aria2 fetches it, over as many
//! connections as the computer has hardware threads.
//!
//! WebKit's own downloader fetches a file over the one connection its
//! response arrived on. aria2 splits a file into ranges and fetches them
//! at once, which is what makes a large file from a server that caps each
//! connection's speed arrive in a fraction of the time. Patching WebKit's
//! network process to do that would mean carrying a download manager in
//! C++ against every WebKit release; handing the transfer over once WebKit
//! has the response (engine/downloads/watch.rs) keeps WebKit unpatched
//! and still decides everything a browser must: which responses are
//! downloads, the file's name, the cookies, Referer and User-Agent sent.
//!
//! One aria2c runs per browser, started with the first download and
//! controlled over its JSON-RPC interface on a loopback port, with a
//! random secret no other process knows. It runs inside Danube's sandbox,
//! so it can reach the network and write to Downloads and nothing else in
//! the home directory, and it stops when Danube does (`--stop-with-process`).
//! This thread owns it: WebKit's thread sends it [`Request`]s, and it
//! answers with [`Update`]s through WebKit's command channel, polling
//! aria2 twice a second while anything is downloading.

mod aria2;
mod options;
mod rpc;
mod status;
mod worker;

use std::path::PathBuf;

pub use worker::run;

/// A download, as long as Danube runs. Never reused.
pub type DownloadId = u64;

/// aria2 refuses more connections than this to one server for one
/// download (`--max-connection-per-server` takes 1 to 16).
const MAX_PER_SERVER: usize = 16;

/// A file for aria2 to fetch, with what WebKit would have sent for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: DownloadId,
    /// The address WebKit's response came from, after any redirects.
    pub uri: String,
    /// The file, already created empty so no other download takes its name.
    pub path: PathBuf,
    /// The `Cookie` header WebKit's cookie jar has for `uri`.
    pub cookie: Option<String>,
    pub referer: Option<String>,
    pub user_agent: String,
}

/// What WebKit's thread asks of this one.
#[derive(Debug)]
pub enum Request {
    Start(Job),
    Cancel(DownloadId),
}

/// How a download is doing, or how it ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    Progress {
        id: DownloadId,
        received: u64,
        /// `None` while the size is not known, or when the server never
        /// says it.
        total: Option<u64>,
        /// Bytes a second, over aria2's last few seconds.
        speed: u64,
        connections: u32,
    },
    Done(DownloadId),
    /// Ended without the file. With `retry`, nothing of it had arrived,
    /// and WebKit's thread lets WebKit fetch it instead: aria2 could not
    /// start, or the server wants something aria2 does not have, such as
    /// a login only the page's session holds.
    Failed {
        id: DownloadId,
        retry: bool,
        /// aria2 was running; `false` when it could not be started.
        started: bool,
        message: String,
    },
    Cancelled(DownloadId),
}

/// How many connections a download is split over: one per hardware
/// thread, unless the settings say otherwise, as split and as connections
/// to one server (which aria2 caps).
#[must_use]
pub fn connections(setting: Option<usize>) -> (usize, usize) {
    let threads = setting.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    let split = threads.max(1);
    (split, split.min(MAX_PER_SERVER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connections_follow_the_threads_and_cap_per_server() {
        assert_eq!(connections(Some(4)), (4, 4));
        assert_eq!(connections(Some(32)), (32, 16));
        assert_eq!(connections(Some(0)), (1, 1));
        let (split, per_server) = connections(None);
        assert!(split >= 1 && per_server <= MAX_PER_SERVER);
    }
}
