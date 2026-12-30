//! Windows and menus through Accessibility: raising and resizing a window,
//! closing it, and reading an app's menu bar for the host's global menu.

mod menu;

use macos_calls::accessibility::Element;
use objc2_core_foundation::{CGPoint, CGSize};

use crate::apps;
pub use menu::{activate_menu, menus};

fn window(pid: i32, id: u32) -> Option<Element> {
    Element::application(pid)
        .elements("AXWindows")
        .into_iter()
        .find(|w| w.window_number() == Some(id))
}

/// Brings a window to the front of macOS's screen and its app forward, so
/// keys go to it and clicks land on it.
pub fn raise(pid: i32, id: u32) {
    apps::activate(pid);
    if let Some(w) = window(pid, id) {
        w.set_flag("AXMain", true);
        let _ = w.perform("AXRaise");
    }
}

/// Asks a window to be this size, in points; the app may keep it within
/// its own limits.
pub fn resize(pid: i32, id: u32, width: f64, height: f64) {
    let Some(w) = window(pid, id) else { return };
    // macOS keeps a window on its screen by shrinking a size that would
    // run past the screen's edge from where the window is, so it goes to
    // the top left first. It is pushed below the menu bar by macOS itself.
    w.set_point("AXPosition", CGPoint { x: 0.0, y: 0.0 });
    // Some apps take a new size in steps, clamping it against the size they
    // had, so it is asked twice.
    for _ in 0..2 {
        w.set_size("AXSize", CGSize { width, height });
    }
}

/// Closes a window the way its close button does, so an app with unsaved
/// work asks about it first.
pub fn close(pid: i32, id: u32) {
    if let Some(button) = window(pid, id).and_then(|w| w.element("AXCloseButton")) {
        let _ = button.perform("AXPress");
    }
}
