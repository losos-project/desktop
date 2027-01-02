//! What the window server lists on the screen, and how fine its pixels are.

use macos_calls::core_graphics::ListedWindow;
use objc2_core_foundation::CGRect;
use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGMainDisplayID,
};

/// One window as the window server lists it.
pub(super) struct Listed {
    pub(super) id: u32,
    pub(super) pid: i32,
    pub(super) layer: i64,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) title: String,
}

impl From<ListedWindow> for Listed {
    fn from(window: ListedWindow) -> Self {
        let (origin, size) = (window.frame().origin, window.frame().size);
        Self {
            id: window.id(),
            pid: window.pid(),
            layer: window.layer(),
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
            title: window.title().to_owned(),
        }
    }
}

impl Listed {
    /// Where the main display is among all of them, in points.
    pub(super) fn screen() -> CGRect {
        CGDisplayBounds(CGMainDisplayID())
    }

    /// Whether it covers all of `screen` and no more, which macOS gives only
    /// to a window in full screen.
    pub(super) fn fills(&self, screen: CGRect) -> bool {
        let here = [self.x, self.y, self.width, self.height];
        let (origin, size) = (screen.origin, screen.size);
        let whole = [origin.x, origin.y, size.width, size.height];
        here.iter()
            .zip(whole)
            .all(|(here, whole)| (here - whole).abs() < 1.0)
    }
}

/// The on-screen windows, front to back.
pub(super) fn list() -> Vec<Listed> {
    ListedWindow::on_screen()
        .into_iter()
        // A window made fully transparent is there to catch the pointer,
        // not to be seen.
        .filter(|w| w.alpha().is_none_or(|alpha| alpha > 0.0))
        .map(Listed::from)
        .collect()
}

/// Pixels per point on the main display: 2 on a Retina Mac, 1 in a
/// machine's virtual display.
pub(super) fn scale() -> f64 {
    let mode = CGDisplayCopyDisplayMode(CGMainDisplayID());
    let points = u32::try_from(CGDisplayMode::width(mode.as_deref()));
    let pixels = u32::try_from(CGDisplayMode::pixel_width(mode.as_deref()));
    match (points, pixels) {
        (Ok(points @ 1..), Ok(pixels @ 1..)) => f64::from(pixels) / f64::from(points),
        _ => 1.0,
    }
}
