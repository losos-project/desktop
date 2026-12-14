//! The windows on the guest's screen: which of them the host should see,
//! how big they are and where, and a stream of pictures for each while
//! someone watches. The list is read every 100 ms, as macOS's is.
//!
//! A window is a normal window of an app, or a popup (menu, tooltip, drop
//! down) shown over the normal window of the same app behind it, which is
//! the one it opened from.

mod geometry;
mod list;
mod scan;
mod stream;
mod streams;
mod sync;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use app_server_core::Hub;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

pub use geometry::Geometry;

use scan::Scanner;
use streams::Streams;

/// The window thread: forever, the window list, its changes, the streams.
pub fn track(hub: &Arc<Hub>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut scanner = Scanner::new();
    let mut streams = Streams::new();
    loop {
        thread::sleep(Duration::from_millis(100));
        let listed = list::Listed::all();
        let current = scanner.scan(&listed);
        sync::sync(hub, &current);
        streams.follow(hub, &current);
    }
}
