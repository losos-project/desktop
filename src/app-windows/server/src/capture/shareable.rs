//! What ScreenCaptureKit offers to capture: windows, and displays to cut
//! popups from.

use std::time::Duration;

use app_windows_protocol::WindowInfo;
use macos_calls::screen_capture::{Display, Shareable};

/// What there is to capture: nothing, if macOS does not say in time.
pub(super) fn shareable() -> Shareable {
    match Shareable::now(Duration::from_secs(5)) {
        Ok(shareable) => shareable.unwrap_or_default(),
        Err(e) => {
            eprintln!("listing windows to capture: {e}");
            Shareable::default()
        }
    }
}

/// The display a window's top left corner is on.
pub(super) fn display_of<'a>(displays: &'a [Display], info: &WindowInfo) -> Option<&'a Display> {
    displays
        .iter()
        .find(|d| {
            let f = d.frame();
            info.x >= f.origin.x
                && info.y >= f.origin.y
                && info.x < f.origin.x + f.size.width
                && info.y < f.origin.y + f.size.height
        })
        .or(displays.first())
}
