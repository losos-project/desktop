//! The windows on the guest's screen: which of them the host should see,
//! how big they are and where, and a stream of pictures for each while
//! someone watches. The list is read every 100 ms then, as macOS's is.
//!
//! A window is a normal window of an app, or a popup (menu, tooltip, drop
//! down) shown over the normal window of the same app behind it, which is
//! the one it opened from.

mod list;
mod pace;
mod scan;
mod stream;
mod streams;
mod sync;

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use app_server_core::Hub;

use crate::apps::Apps;
use crate::uia::Desktop;
use list::Listed;
use pace::Pace;
use scan::Scanner;
use streams::Streams;
use sync::Changes;

/// The window thread.
pub struct Tracker;

impl Tracker {
    /// Forever: the window list, its changes, the streams.
    pub fn run(hub: &Arc<Hub>, apps: Arc<Apps>) {
        let desktop = match Desktop::new() {
            Ok(d) => d,
            Err(e) => return eprintln!("tracking windows: {e}"),
        };
        let mut scanner = Scanner::new(apps);
        let mut streams = Streams::new();
        let mut pace = Pace::default();
        loop {
            thread::sleep(Duration::from_millis(100));
            if !pace.is_due(hub.watched(), Instant::now()) {
                continue;
            }
            let listed = match Listed::all(&desktop) {
                Ok(listed) => listed,
                Err(e) => {
                    eprintln!("listing windows: {e}");
                    continue;
                }
            };
            let current = scanner.scan(&listed);
            Changes::apply(hub, &current);
            streams.follow(hub, &current);
        }
    }
}
