//! What ScreenCaptureKit offers to capture: windows, and displays to cut
//! popups from.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use app_windows_protocol::WindowInfo;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::{SCDisplay, SCShareableContent, SCWindow};

/// An Objective-C object moved to another thread. ScreenCaptureKit's
/// objects are thread-safe; objc2 just cannot know that.
struct Sendable<T>(T);
// SAFETY: see above; only ScreenCaptureKit's immutable objects are wrapped.
unsafe impl<T> Send for Sendable<T> {}

/// ScreenCaptureKit's handle on each window, which is what a stream
/// captures, by window number, and on each display, which popups are cut
/// from.
pub(super) struct Shareable {
    pub(super) windows: HashMap<u32, Retained<SCWindow>>,
    pub(super) displays: Vec<Retained<SCDisplay>>,
}

pub(super) fn shareable() -> Shareable {
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            if !error.is_null() {
                let error = unsafe { &*error };
                eprintln!(
                    "listing windows to capture: {}",
                    error.localizedDescription()
                );
            }
            let _ = tx.send(Sendable(unsafe { Retained::retain(content) }));
        },
    );
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, true, &block,
        );
    }
    let Ok(Sendable(Some(content))) = rx.recv_timeout(Duration::from_secs(5)) else {
        return Shareable {
            windows: HashMap::new(),
            displays: Vec::new(),
        };
    };
    let windows = unsafe { content.windows() };
    Shareable {
        windows: windows
            .iter()
            .map(|w| (unsafe { w.windowID() }, w))
            .collect(),
        displays: unsafe { content.displays() }.iter().collect(),
    }
}

/// The display a window's top left corner is on.
pub(super) fn display_of(
    displays: &[Retained<SCDisplay>],
    info: &WindowInfo,
) -> Option<Retained<SCDisplay>> {
    displays
        .iter()
        .find(|d| {
            let f = unsafe { d.frame() };
            info.x >= f.origin.x
                && info.y >= f.origin.y
                && info.x < f.origin.x + f.size.width
                && info.y < f.origin.y + f.size.height
        })
        .or(displays.first())
        .cloned()
}
