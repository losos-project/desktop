//! Which windows there are, and a video stream of each.
//!
//! Ten times a second the window thread asks the window server which windows
//! are on screen (`CGWindowListCopyWindowInfo`, cheap and in front-to-back
//! order) and tells watching clients what opened, moved, changed or closed.
//! A window it has not seen before gets a ScreenCaptureKit stream of its
//! own (`SCContentFilter(desktopIndependentWindow:)`), which sees the window
//! whole whatever covers it on macOS's screen, and only sends a picture when
//! the window's content changed. A popup is captured from the display
//! instead, cut to its own frame with nothing but it in the picture: menus
//! are drawn over a backdrop of the whole screen, which a window-alone
//! capture squeezes into the menu's size. Each picture is encoded by its own
//! VideoToolbox session: H.264, real time, no reordered frames, so every
//! picture can be shown the moment it arrives.

mod backoff;
mod encoder;
mod kinds;
mod list;
mod output;
mod screenshot;
mod shareable;
mod stream;
mod streams;
mod windows;

use std::collections::HashMap;
use std::ptr;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use app_server_core::Hub;

pub use encoder::encoder_kind;
use list::{list, scale};
use streams::Streams;
use windows::{current, tell};

/// How often the window list is read: often enough that a menu shows
/// about when it would on a Mac.
const TICK: Duration = Duration::from_millis(100);

/// The most pictures a second any window sends.
const FPS: i32 = 60;

/// A CoreFoundation object as the Foundation class it is toll-free bridged
/// with.
fn toll_free<C: ?Sized, F>(cf: &C) -> &F {
    // SAFETY: only used between toll-free bridged pairs (CFString and
    // NSString, CFDictionary and NSDictionary, CFArray and NSArray), which
    // are the same object.
    unsafe { &*ptr::from_ref(cf).cast::<F>() }
}

/// The window thread: forever, the window list, its changes, the streams.
pub fn track(hub: &Arc<Hub>) {
    let mut streams = Streams::default();
    let mut bundles: HashMap<i32, Option<String>> = HashMap::new();
    loop {
        thread::sleep(TICK);
        let scale = scale();
        let listed = list();
        let current = current(&listed, scale, &mut bundles);
        // Processes come and go with their numbers reused.
        bundles.retain(|pid, _| listed.iter().any(|w| w.pid == *pid));

        let watched = hub.watched();
        tell(hub, &current);
        streams.follow(hub, &current, watched);
    }
}
